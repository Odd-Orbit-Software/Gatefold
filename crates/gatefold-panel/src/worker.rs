//! The panel worker: one thread that owns the [`Panel`].
//!
//! - It has **one slot** for the next frame. A new request replaces a request
//!   that did not start. When the owner skips ten tracks quickly, the panel
//!   does at most two refreshes: the one in progress and the newest one.
//! - A request can have a `not_before` time. The worker does not start the
//!   refresh before that time.
//! - If the frame is the same as the frame on the panel, the worker does not
//!   do a refresh. It reports `Skipped`.
//! - After each request, the worker calls the report callback. The report
//!   contains the idle time before the refresh, so the caller can learn the
//!   warm and cold refresh times.
//!
//! The worker uses only `std` threads, so it does not depend on an async
//! runtime. The callback can send the report into any channel.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::{IndexedFrame, Panel, RefreshSpeed, RefreshStats};

/// A request to show a frame.
#[derive(Clone, Debug)]
pub struct ShowRequest {
    /// Caller's id. The report carries the same id.
    pub id: u64,
    pub frame: Arc<IndexedFrame>,
    pub speed: RefreshSpeed,
    /// Do not start the refresh before this time.
    pub not_before: Option<Instant>,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    /// The panel did the refresh.
    Shown(RefreshStats),
    /// The frame was already on the panel. No refresh.
    Skipped,
    /// The panel returned an error. The panel content is unknown.
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct RefreshReport {
    pub id: u64,
    pub frame_hash: u64,
    pub speed: RefreshSpeed,
    pub started: Instant,
    pub finished: Instant,
    /// Time from the end of the previous refresh to the start of this one.
    /// `None` for the first refresh of the worker.
    pub idle_before: Option<Duration>,
    pub outcome: Outcome,
}

/// A fast content hash of a frame, for the same-content check.
pub fn frame_hash(frame: &IndexedFrame) -> u64 {
    let mut h = DefaultHasher::new();
    frame.width().hash(&mut h);
    frame.height().hash(&mut h);
    frame.pixels().hash(&mut h);
    h.finish()
}

#[derive(Default)]
struct State {
    pending: Option<ShowRequest>,
    in_progress: Option<u64>,
    shutdown: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

pub struct PanelWorker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl PanelWorker {
    pub fn spawn<F>(panel: Box<dyn Panel>, on_report: F) -> Self
    where
        F: FnMut(RefreshReport) + Send + 'static,
    {
        Self::spawn_after(panel, None, on_report)
    }

    /// Like [`PanelWorker::spawn`], when the panel already shows the frame
    /// with the hash `shown` (from before a restart). A request for that
    /// frame then reports `Skipped`.
    pub fn spawn_after<F>(panel: Box<dyn Panel>, shown: Option<u64>, on_report: F) -> Self
    where
        F: FnMut(RefreshReport) + Send + 'static,
    {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        });
        let thread_shared = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("panel-worker".into())
            .spawn(move || run(panel, shown, thread_shared, on_report))
            .expect("spawning the panel worker thread");
        Self {
            shared,
            thread: Some(thread),
        }
    }

    /// Put a request in the slot. Returns the id of the request that it
    /// replaced, if a request was waiting.
    pub fn submit(&self, request: ShowRequest) -> Option<u64> {
        let mut state = self.shared.state.lock().expect("panel worker lock");
        let replaced = state.pending.replace(request).map(|r| r.id);
        self.shared.wake.notify_one();
        replaced
    }

    /// Remove the waiting request, if any. A refresh in progress continues.
    pub fn cancel_pending(&self) -> Option<u64> {
        let mut state = self.shared.state.lock().expect("panel worker lock");
        state.pending.take().map(|r| r.id)
    }

    /// The id of the refresh in progress, if any.
    pub fn in_progress(&self) -> Option<u64> {
        self.shared
            .state
            .lock()
            .expect("panel worker lock")
            .in_progress
    }

    /// Stop the worker. A refresh in progress completes first (stopping the
    /// panel during a refresh can latch it into a fault). A waiting request
    /// is dropped.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        {
            let mut state = self.shared.state.lock().expect("panel worker lock");
            state.shutdown = true;
            state.pending = None;
            self.shared.wake.notify_one();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for PanelWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run<F>(mut panel: Box<dyn Panel>, shown: Option<u64>, shared: Arc<Shared>, mut on_report: F)
where
    F: FnMut(RefreshReport),
{
    let mut shown_hash: Option<u64> = shown;
    let mut last_finished: Option<Instant> = None;
    loop {
        let request = {
            let mut state = shared.state.lock().expect("panel worker lock");
            loop {
                if state.shutdown {
                    return;
                }
                let wait = match &state.pending {
                    None => None,
                    Some(r) => match r.not_before {
                        Some(t) if t > Instant::now() => Some(t - Instant::now()),
                        _ => break,
                    },
                };
                state = match wait {
                    None => shared.wake.wait(state).expect("panel worker lock"),
                    Some(d) => {
                        shared
                            .wake
                            .wait_timeout(state, d)
                            .expect("panel worker lock")
                            .0
                    }
                };
            }
            let request = state.pending.take().expect("checked above");
            state.in_progress = Some(request.id);
            request
        };

        let hash = frame_hash(&request.frame);
        let started = Instant::now();
        let idle_before = last_finished.map(|t| started.duration_since(t));
        let outcome = if shown_hash == Some(hash) {
            Outcome::Skipped
        } else {
            match panel.show(&request.frame, request.speed) {
                Ok(stats) => {
                    shown_hash = Some(hash);
                    Outcome::Shown(stats)
                }
                Err(e) => {
                    shown_hash = None;
                    Outcome::Failed(e.to_string())
                }
            }
        };
        let finished = Instant::now();
        if !matches!(outcome, Outcome::Skipped) {
            last_finished = Some(finished);
        }
        shared.state.lock().expect("panel worker lock").in_progress = None;
        on_report(RefreshReport {
            id: request.id,
            frame_hash: hash,
            speed: request.speed,
            started,
            finished,
            idle_before,
            outcome,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::{Colour, PanelError, PanelProfile};

    /// A panel that takes `delay` for each refresh and records each frame.
    struct SlowPanel {
        profile: PanelProfile,
        delay: Duration,
        shown: Arc<Mutex<Vec<u8>>>,
        fail: bool,
    }

    impl Panel for SlowPanel {
        fn profile(&self) -> &PanelProfile {
            &self.profile
        }

        fn show(
            &mut self,
            frame: &IndexedFrame,
            _speed: RefreshSpeed,
        ) -> Result<RefreshStats, PanelError> {
            std::thread::sleep(self.delay);
            if self.fail {
                return Err(PanelError::Gpio("test failure".into()));
            }
            self.shown.lock().unwrap().push(frame.get(0, 0));
            Ok(RefreshStats::default())
        }
    }

    fn frame(c: Colour) -> Arc<IndexedFrame> {
        Arc::new(IndexedFrame::filled(8, 4, c))
    }

    fn req(id: u64, c: Colour) -> ShowRequest {
        ShowRequest {
            id,
            frame: frame(c),
            speed: RefreshSpeed::Fast,
            not_before: None,
        }
    }

    fn worker(
        delay_ms: u64,
        fail: bool,
    ) -> (
        PanelWorker,
        mpsc::Receiver<RefreshReport>,
        Arc<Mutex<Vec<u8>>>,
    ) {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let panel = SlowPanel {
            profile: PanelProfile::inky_impression_13(),
            delay: Duration::from_millis(delay_ms),
            shown: Arc::clone(&shown),
            fail,
        };
        let (tx, rx) = mpsc::channel();
        let w = PanelWorker::spawn(Box::new(panel), move |r| {
            let _ = tx.send(r);
        });
        (w, rx, shown)
    }

    fn wait_until_busy(w: &PanelWorker, id: u64) {
        let end = Instant::now() + Duration::from_secs(2);
        while w.in_progress() != Some(id) {
            assert!(Instant::now() < end, "request {id} did not start");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn newer_request_replaces_waiting_one() {
        let (w, rx, shown) = worker(100, false);
        w.submit(req(1, Colour::Red));
        wait_until_busy(&w, 1);
        assert_eq!(w.submit(req(2, Colour::Blue)), None);
        assert_eq!(w.submit(req(3, Colour::Green)), Some(2));
        assert_eq!(w.submit(req(4, Colour::Yellow)), Some(3));
        let ids: Vec<u64> = (0..2)
            .map(|_| rx.recv_timeout(Duration::from_secs(2)).unwrap().id)
            .collect();
        assert_eq!(ids, [1, 4]);
        assert_eq!(
            *shown.lock().unwrap(),
            [Colour::Red.code(), Colour::Yellow.code()]
        );
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn the_frame_from_before_a_restart_is_skipped() {
        let panel = SlowPanel {
            profile: PanelProfile::inky_impression_13(),
            delay: Duration::from_millis(1),
            shown: Arc::new(Mutex::new(Vec::new())),
            fail: false,
        };
        let before = frame_hash(&req(1, Colour::Red).frame);
        let (tx, rx) = mpsc::channel();
        let w = PanelWorker::spawn_after(Box::new(panel), Some(before), move |r| {
            let _ = tx.send(r);
        });
        w.submit(req(1, Colour::Red));
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(r.outcome, Outcome::Skipped));
        w.submit(req(2, Colour::Blue));
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(r.outcome, Outcome::Shown(_)));
    }

    #[test]
    fn same_frame_is_skipped() {
        let (w, rx, shown) = worker(1, false);
        w.submit(req(1, Colour::Red));
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(first.outcome, Outcome::Shown(_)));
        assert_eq!(first.idle_before, None);
        w.submit(req(2, Colour::Red));
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(second.outcome, Outcome::Skipped));
        w.submit(req(3, Colour::Blue));
        let third = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(third.outcome, Outcome::Shown(_)));
        assert!(third.idle_before.is_some());
        assert_eq!(shown.lock().unwrap().len(), 2);
    }

    #[test]
    fn not_before_delays_the_refresh() {
        let (w, rx, _) = worker(1, false);
        let at = Instant::now() + Duration::from_millis(150);
        w.submit(ShowRequest {
            not_before: Some(at),
            ..req(1, Colour::Red)
        });
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(r.started >= at);
    }

    #[test]
    fn replacing_a_delayed_request_uses_the_new_time() {
        let (w, rx, _) = worker(1, false);
        w.submit(ShowRequest {
            not_before: Some(Instant::now() + Duration::from_secs(60)),
            ..req(1, Colour::Red)
        });
        std::thread::sleep(Duration::from_millis(20));
        w.submit(req(2, Colour::Blue));
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(r.id, 2);
    }

    #[test]
    fn failure_is_reported_and_next_frame_is_not_skipped() {
        let (w, rx, _) = worker(1, true);
        w.submit(req(1, Colour::Red));
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(r.outcome, Outcome::Failed(_)));
        w.submit(req(2, Colour::Red));
        let r = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            matches!(r.outcome, Outcome::Failed(_)),
            "a failed frame must be tried again"
        );
    }

    #[test]
    fn shutdown_waits_for_refresh_and_drops_pending() {
        let (w, rx, shown) = worker(100, false);
        w.submit(req(1, Colour::Red));
        wait_until_busy(&w, 1);
        w.submit(req(2, Colour::Blue));
        w.shutdown();
        assert_eq!(*shown.lock().unwrap(), [Colour::Red.code()]);
        assert_eq!(rx.try_iter().map(|r| r.id).collect::<Vec<_>>(), [1]);
    }
}

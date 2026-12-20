//! The Director: Gatefold's decision state machine.
//!
//! The Director is pure. It receives events and the current time, and it
//! returns effects. It does no I/O and reads no clock, so tests can run hours
//! of a slideshow in microseconds.
//!
//! It runs the photo slideshow and the now-playing scene. Account selection
//! is in [`select`]. The caller gives the Director a key for the scene that
//! must be on the screen ([`Event::NowPlaying`]), and the Director decides
//! when it goes to the panel. With anticipation (plan §5.3), the caller also
//! gives the key of the next item and the time to start its refresh, so the
//! refresh completes when the next item starts.

pub mod select;
pub mod slideshow;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub use slideshow::{Order, SlideshowSettings};

/// The id of a photo in the store.
pub type PhotoId = String;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The photos that can show now: processed and enabled, in upload order.
    Photos(Vec<PhotoId>),
    Slideshow(SlideshowSettings),
    /// The panel worker finished a request.
    Refreshed {
        request: u64,
        ok: bool,
    },
    /// The owner asked for the next photo now (web UI, API or button).
    NextPhoto,
    /// The owner asked for this photo now. If the panel is busy, the photo
    /// shows after the refresh in progress.
    ShowNow(PhotoId),
    /// The owner asked for the photo before the current one (a button).
    PreviousPhoto,
    /// The owner asked to draw the screen again, for example to clear a
    /// ghost image (a button).
    Redraw,
    /// The now-playing scene that must be on the screen, as a key that
    /// changes when the screen must change (a new item, pause, a new
    /// layout). `None`: nothing plays, show photos.
    NowPlaying(Option<SceneInfo>),
    /// Quiet hours started or ended (plan §5.3). The caller sends this when
    /// the hold changes.
    Hold(Hold),
    /// The time from [`Director::next_wakeup`] came.
    Tick,
}

/// What quiet hours hold on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    /// No quiet hours now.
    #[default]
    Off,
    /// The slideshow stops. Now playing still shows. A photo that the owner
    /// asks for still shows.
    Photos,
    /// No refreshes, except a photo that the owner asks for.
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Send this photo's frame to the panel worker with this request id.
    ShowPhoto { request: u64, photo: PhotoId },
    /// Render the now-playing scene with this key and send it to the panel
    /// worker with this request id.
    ShowNowPlaying { request: u64, scene: String },
}

/// The now-playing scene that must be on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneInfo {
    /// Changes when the screen must change (a new item, pause, a new layout).
    pub key: String,
    /// Anticipation: the key of the next item, and when its refresh must
    /// start. `None`: no anticipation for this item.
    pub next: Option<(String, Instant)>,
}

impl SceneInfo {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            next: None,
        }
    }
}

/// What a request shows.
#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Photo(PhotoId),
    Scene(String),
}

/// The number of shown photos that [`Event::PreviousPhoto`] can go back.
pub const HISTORY: usize = 50;

/// After a failed refresh, wait this long before the next try.
pub const RETRY_AFTER: Duration = Duration::from_secs(60);

/// After a change of the now-playing scene, wait this long before the
/// refresh. When the owner skips several tracks quickly, only the last one
/// goes to the panel (plan §5.3, settle delay).
pub const SETTLE: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub struct Director {
    slideshow: slideshow::Slideshow,
    /// The last photo on the panel. While a scene shows, this is the photo
    /// that the scene interrupted.
    current: Option<PhotoId>,
    /// The now-playing scene that must show, and when it can go to the
    /// panel.
    scene: Option<(String, Instant)>,
    /// Anticipation for the scene: the next key and when to start it.
    scene_next: Option<(String, Instant)>,
    /// The now-playing scene on the panel. `None`: a photo (or nothing).
    scene_shown: Option<String>,
    /// When the next photo is due. `None`: nothing to do.
    due: Option<Instant>,
    /// The request that the panel worker has now.
    in_flight: Option<(u64, Shown)>,
    /// A photo the owner asked for, to show at the next step.
    wanted: Option<PhotoId>,
    /// The owner asked for a photo (next or a given photo). Quiet hours let
    /// this one photo through.
    asked: bool,
    hold: Hold,
    /// The photos shown before the current one, oldest first.
    history: VecDeque<PhotoId>,
    /// The photo in flight goes back in the history: do not add the current
    /// photo to the history when it shows.
    going_back: bool,
    /// `wanted` goes back in the history (previous photo, redraw).
    wanted_back: bool,
    next_request: u64,
}

impl Director {
    /// `seed` drives the shuffle order. Use a fixed value in tests.
    pub fn new(settings: SlideshowSettings, seed: u64) -> Self {
        Self {
            slideshow: slideshow::Slideshow::new(settings, seed),
            current: None,
            scene: None,
            scene_next: None,
            scene_shown: None,
            due: None,
            in_flight: None,
            wanted: None,
            asked: false,
            hold: Hold::Off,
            history: VecDeque::new(),
            going_back: false,
            wanted_back: false,
            next_request: 1,
        }
    }

    /// After a restart: show `photo` first, if it is still in the
    /// slideshow. With the panel frame kept, the panel then does not
    /// refresh.
    pub fn resume(&mut self, photo: PhotoId) {
        self.wanted = Some(photo);
    }

    pub fn current_photo(&self) -> Option<&PhotoId> {
        self.current.as_ref()
    }

    /// The time at which the caller must send [`Event::Tick`]. `None` while a
    /// refresh is in progress or when there is nothing to do.
    pub fn next_wakeup(&self) -> Option<Instant> {
        if self.in_flight.is_some() {
            return None;
        }
        // While a hold stops a refresh, there is nothing to wake for: the
        // caller sends Event::Hold when the hold ends.
        let photos_held = self.hold != Hold::Off && !self.asked;
        match &self.scene {
            _ if self.hold == Hold::All && !self.asked => None,
            None if photos_held => None,
            Some(_) if self.scene_done() => self
                .scene_next
                .as_ref()
                .filter(|(k, _)| self.scene_shown.as_ref() != Some(k))
                .map(|(_, at)| *at),
            Some((_, at)) => Some(*at),
            None => self.due,
        }
    }

    /// True when the panel shows the scene, or already shows the next item
    /// of the scene (anticipation).
    fn scene_done(&self) -> bool {
        let Some(shown) = &self.scene_shown else {
            return false;
        };
        self.scene.as_ref().is_some_and(|(k, _)| k == shown)
            || self.scene_next.as_ref().is_some_and(|(k, _)| k == shown)
    }

    /// True when the panel shows a now-playing scene.
    pub fn showing_scene(&self) -> bool {
        self.scene_shown.is_some()
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Effect> {
        match event {
            Event::Photos(photos) => {
                let current_gone = self.current.as_ref().is_some_and(|c| !photos.contains(c));
                self.slideshow.set_photos(photos);
                if self.slideshow.is_empty() {
                    self.due = None;
                } else if self.current.is_none() || current_gone {
                    self.due = Some(now);
                } else if self.due.is_none() {
                    // A second photo arrived while one photo was showing.
                    self.due = Some(now + self.slideshow.interval());
                }
            }
            Event::Slideshow(settings) => {
                self.slideshow.set_settings(settings);
                if let Some(due) = self.due
                    && self.current.is_some()
                    && self.in_flight.is_none()
                {
                    // Keep the time of the last change; apply the new interval.
                    let shown = due.checked_sub(self.slideshow.previous_interval());
                    if let Some(shown) = shown {
                        self.due = Some(shown + self.slideshow.interval());
                    }
                }
            }
            Event::Refreshed { request, ok } => {
                match self.in_flight.take_if(|(id, _)| *id == request) {
                    Some((_, Shown::Photo(photo))) => {
                        let back = std::mem::take(&mut self.going_back);
                        if ok {
                            if let Some(old) = self.current.take()
                                && !back
                                && old != photo
                            {
                                self.history.push_back(old);
                                if self.history.len() > HISTORY {
                                    self.history.pop_front();
                                }
                            }
                            self.current = Some(photo);
                            self.scene_shown = None;
                            self.due = Some(now + self.slideshow.interval());
                        } else {
                            self.due = Some(now + RETRY_AFTER);
                        }
                        if self.wanted.is_some() {
                            self.due = Some(now);
                        }
                    }
                    Some((_, Shown::Scene(key))) => {
                        if ok {
                            self.scene_shown = Some(key);
                        } else if let Some((_, at)) = &mut self.scene {
                            *at = now + RETRY_AFTER;
                        }
                        if self.scene.is_none() {
                            // Playback stopped during the refresh.
                            self.photo_after_scene(now);
                        }
                    }
                    None => {}
                }
            }
            Event::NowPlaying(Some(info)) => {
                if self.scene.as_ref().is_none_or(|(k, _)| *k != info.key) {
                    // The anticipated item is now the current item: no
                    // refresh is necessary, so no settle delay either.
                    let at = if self.scene_shown.as_ref() == Some(&info.key) {
                        now
                    } else {
                        now + SETTLE
                    };
                    self.scene = Some((info.key, at));
                }
                self.scene_next = info.next;
            }
            Event::NowPlaying(None) => {
                self.scene_next = None;
                if self.scene.take().is_some() && self.scene_shown.is_some() {
                    self.photo_after_scene(now);
                }
            }
            Event::NextPhoto => {
                if !self.slideshow.is_empty() {
                    self.due = Some(now);
                    self.asked = true;
                }
            }
            Event::ShowNow(photo) => {
                if self.slideshow.contains(&photo) {
                    self.wanted = Some(photo);
                    self.wanted_back = false;
                    self.due = Some(now);
                    self.asked = true;
                }
            }
            Event::PreviousPhoto => {
                while let Some(p) = self.history.pop_back() {
                    if self.slideshow.contains(&p) {
                        self.wanted = Some(p);
                        self.wanted_back = true;
                        self.due = Some(now);
                        self.asked = true;
                        break;
                    }
                }
            }
            Event::Redraw => {
                if let (Some(shown), Some((key, at))) = (&self.scene_shown, &mut self.scene)
                    && shown == key
                {
                    // Draw the scene again.
                    *at = now;
                    self.scene_shown = None;
                    self.asked = true;
                } else if self.scene.is_none() && self.current.is_some() {
                    self.wanted = self.current.clone();
                    self.wanted_back = true;
                    self.due = Some(now);
                    self.asked = true;
                }
            }
            Event::Hold(hold) => self.hold = hold,
            Event::Tick => {}
        }
        self.step(now)
    }

    /// Playback ended: show the photo that the scene interrupted, now.
    fn photo_after_scene(&mut self, now: Instant) {
        if self.wanted.is_none() {
            self.wanted = self.current.clone();
        }
        self.due = Some(now);
    }

    fn step(&mut self, now: Instant) -> Vec<Effect> {
        if self.in_flight.is_some() {
            return Vec::new();
        }
        if self.hold == Hold::All && !self.asked {
            return Vec::new();
        }
        if let Some((key, at)) = self.scene.as_ref().filter(|_| self.hold != Hold::All) {
            let key = if self.scene_done() {
                // Anticipation starts only when the current item shows, so
                // an item never replaces itself before it is on the panel.
                match &self.scene_next {
                    Some((next, at))
                        if self.scene.as_ref().map(|s| &s.0) == self.scene_shown.as_ref()
                            && *at <= now =>
                    {
                        next.clone()
                    }
                    _ => return Vec::new(),
                }
            } else if *at > now {
                return Vec::new();
            } else {
                key.clone()
            };
            let request = self.next_request;
            self.next_request += 1;
            self.in_flight = Some((request, Shown::Scene(key.clone())));
            return vec![Effect::ShowNowPlaying {
                request,
                scene: key,
            }];
        }
        if self.due.is_none_or(|due| due > now) {
            return Vec::new();
        }
        if self.hold != Hold::Off && !self.asked {
            return Vec::new();
        }
        self.asked = false;
        let wanted = self.wanted.take().filter(|p| self.slideshow.contains(p));
        self.going_back = std::mem::take(&mut self.wanted_back) && wanted.is_some();
        match wanted.or_else(|| self.slideshow.next(self.current.as_deref())) {
            Some(photo) => {
                let request = self.next_request;
                self.next_request += 1;
                self.in_flight = Some((request, Shown::Photo(photo.clone())));
                vec![Effect::ShowPhoto { request, photo }]
            }
            None => {
                // Only the current photo can show. Look again later.
                self.due = Some(now + self.slideshow.interval());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    fn settings(order: Order) -> SlideshowSettings {
        SlideshowSettings {
            interval: 15 * MIN,
            order,
        }
    }

    fn ids(n: usize) -> Vec<PhotoId> {
        (0..n).map(|i| format!("p{i}")).collect()
    }

    /// Run the Director until `end`: answer each show at once with success.
    /// Returns the shown photos with their times since `start`.
    fn run(d: &mut Director, start: Instant, end: Duration) -> Vec<(Duration, PhotoId)> {
        let mut shown = Vec::new();
        let mut effects = d.handle(Event::Tick, start);
        let mut now = start;
        loop {
            for e in std::mem::take(&mut effects) {
                let Effect::ShowPhoto { request, photo } = e else {
                    panic!("{e:?}")
                };
                shown.push((now - start, photo));
                effects.extend(d.handle(Event::Refreshed { request, ok: true }, now));
            }
            match d.next_wakeup() {
                Some(t) if t - start <= end => {
                    now = t;
                    effects = d.handle(Event::Tick, now);
                }
                _ => return shown,
            }
        }
    }

    fn done(d: &mut Director, fx: &[Effect], now: Instant) -> Vec<Effect> {
        let request = match fx {
            [Effect::ShowPhoto { request, .. }] | [Effect::ShowNowPlaying { request, .. }] => {
                *request
            }
            _ => panic!("{fx:?}"),
        };
        d.handle(Event::Refreshed { request, ok: true }, now)
    }

    fn shown_photo(fx: &[Effect]) -> PhotoId {
        match fx {
            [Effect::ShowPhoto { photo, .. }] => photo.clone(),
            _ => panic!("{fx:?}"),
        }
    }

    #[test]
    fn a_restart_shows_the_kept_photo_first_if_it_is_still_there() {
        let t0 = Instant::now();
        let photos = ids(4);
        let mut d = Director::new(settings(Order::Shuffle), 7);
        d.resume(photos[2].clone());
        let fx = d.handle(Event::Photos(photos.clone()), t0);
        assert_eq!(shown_photo(&fx), photos[2]);
        // A deleted photo: the slideshow starts as usual.
        let mut d = Director::new(settings(Order::Upload), 7);
        d.resume("gone".into());
        let fx = d.handle(Event::Photos(photos), t0);
        assert_ne!(shown_photo(&fx), "gone");
    }

    #[test]
    fn previous_goes_back_through_the_history() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(4)), t0);
        let first = shown_photo(&fx);
        assert!(done(&mut d, &fx, t0).is_empty());
        let fx = d.handle(Event::NextPhoto, t0);
        let second = shown_photo(&fx);
        assert!(done(&mut d, &fx, t0).is_empty());
        let fx = d.handle(Event::NextPhoto, t0);
        let third = shown_photo(&fx);
        assert!(done(&mut d, &fx, t0).is_empty());
        // Back twice: the second photo, then the first.
        let fx = d.handle(Event::PreviousPhoto, t0);
        assert_eq!(shown_photo(&fx), second);
        assert!(done(&mut d, &fx, t0).is_empty());
        let fx = d.handle(Event::PreviousPhoto, t0);
        assert_eq!(shown_photo(&fx), first);
        assert!(done(&mut d, &fx, t0).is_empty());
        // No more history: nothing happens.
        assert!(d.handle(Event::PreviousPhoto, t0).is_empty());
        assert_ne!(first, third);
    }

    #[test]
    fn redraw_shows_the_same_picture_again() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        let first = shown_photo(&fx);
        assert!(done(&mut d, &fx, t0).is_empty());
        let fx = d.handle(Event::Redraw, t0);
        assert_eq!(shown_photo(&fx), first);
        assert!(done(&mut d, &fx, t0).is_empty());
        // The redraw does not add the photo to the history.
        assert!(d.handle(Event::PreviousPhoto, t0).is_empty());
        // A scene on the panel draws again at once, with no settle delay.
        d.handle(Event::NowPlaying(Some(SceneInfo::new("a"))), t0);
        let fx = d.handle(Event::Tick, t0 + SETTLE);
        assert!(done(&mut d, &fx, t0 + SETTLE).is_empty());
        let fx = d.handle(Event::Redraw, t0 + SETTLE);
        assert_eq!(
            fx,
            vec![Effect::ShowNowPlaying {
                request: 4,
                scene: "a".into()
            }]
        );
    }

    #[test]
    fn quiet_hours_stop_the_slideshow_until_they_end() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        assert!(done(&mut d, &fx, t0).is_empty());
        assert!(d.handle(Event::Hold(Hold::Photos), t0).is_empty());
        // The photo is due, but the hold stops it, and the Director asks
        // for no wakeup, so the caller does not spin.
        let t1 = t0 + 20 * MIN;
        assert!(d.handle(Event::Tick, t1).is_empty());
        assert_eq!(d.next_wakeup(), None);
        // Now playing still shows during a photo hold.
        assert!(
            d.handle(Event::NowPlaying(Some(SceneInfo::new("a"))), t1)
                .is_empty()
        );
        let fx = d.handle(Event::Tick, t1 + SETTLE);
        assert!(matches!(fx[..], [Effect::ShowNowPlaying { .. }]));
        assert!(done(&mut d, &fx, t1 + SETTLE).is_empty());
        // Playback ends: the scene stays on the panel until the hold ends.
        let t2 = t1 + 10 * MIN;
        assert!(d.handle(Event::NowPlaying(None), t2).is_empty());
        // The owner asks for the next photo: it shows.
        let fx = d.handle(Event::NextPhoto, t2);
        assert!(matches!(fx[..], [Effect::ShowPhoto { .. }]));
        assert!(done(&mut d, &fx, t2).is_empty());
        // The hold ends after the photo was due: the slideshow continues.
        let t3 = t2 + 60 * MIN;
        let fx = d.handle(Event::Hold(Hold::Off), t3);
        assert!(matches!(fx[..], [Effect::ShowPhoto { .. }]));
    }

    #[test]
    fn a_full_hold_also_stops_now_playing() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        assert!(done(&mut d, &fx, t0).is_empty());
        d.handle(Event::Hold(Hold::All), t0);
        d.handle(Event::NowPlaying(Some(SceneInfo::new("a"))), t0);
        assert!(d.handle(Event::Tick, t0 + SETTLE).is_empty());
        assert_eq!(d.next_wakeup(), None);
        // When the hold ends, the scene goes to the panel.
        let fx = d.handle(Event::Hold(Hold::Off), t0 + 60 * MIN);
        assert!(matches!(fx[..], [Effect::ShowNowPlaying { .. }]));
    }

    #[test]
    fn a_scene_settles_then_shows_and_the_photo_comes_back() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        assert!(done(&mut d, &fx, t0).is_empty());
        // Play: nothing before the settle delay.
        assert!(
            d.handle(Event::NowPlaying(Some(SceneInfo::new("a"))), t0)
                .is_empty()
        );
        assert_eq!(d.next_wakeup(), Some(t0 + SETTLE));
        // A skip during the settle delay starts the delay again.
        let t1 = t0 + Duration::from_secs(2);
        assert!(
            d.handle(Event::NowPlaying(Some(SceneInfo::new("b"))), t1)
                .is_empty()
        );
        let fx = d.handle(Event::Tick, t1 + SETTLE);
        assert_eq!(
            fx,
            [Effect::ShowNowPlaying {
                request: 2,
                scene: "b".into()
            }]
        );
        let t2 = t1 + SETTLE;
        assert!(done(&mut d, &fx, t2).is_empty());
        assert!(d.showing_scene());
        // The slideshow waits while the scene shows.
        assert_eq!(d.next_wakeup(), None);
        assert!(d.handle(Event::Tick, t2 + 60 * MIN).is_empty());
        // The same key again: no refresh.
        assert!(
            d.handle(Event::NowPlaying(Some(SceneInfo::new("b"))), t2 + 61 * MIN)
                .is_empty()
        );
        // Stop: the interrupted photo comes back at once.
        let fx = d.handle(Event::NowPlaying(None), t2 + 62 * MIN);
        assert_eq!(
            fx,
            [Effect::ShowPhoto {
                request: 3,
                photo: "p0".into()
            }]
        );
        assert!(done(&mut d, &fx, t2 + 62 * MIN).is_empty());
        assert!(!d.showing_scene());
        assert_eq!(d.next_wakeup(), Some(t2 + 62 * MIN + 15 * MIN));
    }

    #[test]
    fn anticipation_shows_the_next_item_before_it_starts() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(2)), t0);
        done(&mut d, &fx, t0);
        let start_next = t0 + 5 * MIN;
        let info = |key: &str, next: Option<(&str, Instant)>| {
            Event::NowPlaying(Some(SceneInfo {
                key: key.into(),
                next: next.map(|(k, t)| (k.into(), t)),
            }))
        };
        d.handle(info("a", Some(("b", start_next))), t0);
        let fx = d.handle(Event::Tick, t0 + SETTLE);
        assert!(matches!(&fx[..], [Effect::ShowNowPlaying { scene, .. }] if scene == "a"));
        done(&mut d, &fx, t0 + SETTLE);
        assert_eq!(d.next_wakeup(), Some(start_next));
        let fx = d.handle(Event::Tick, start_next);
        assert!(matches!(&fx[..], [Effect::ShowNowPlaying { scene, .. }] if scene == "b"));
        done(&mut d, &fx, start_next);
        // "a" still plays: no correction back to "a".
        assert!(
            d.handle(info("a", Some(("b", start_next))), start_next)
                .is_empty()
        );
        assert_eq!(d.next_wakeup(), None);
        // "b" starts: it is already on the panel.
        let t = start_next + Duration::from_secs(20);
        assert!(d.handle(info("b", None), t).is_empty());
        assert!(d.handle(Event::Tick, t + SETTLE).is_empty());
        // A wrong prediction: "c" plays instead. One refresh corrects it.
        let fx = d.handle(info("c", None), t + MIN);
        assert!(fx.is_empty());
        let fx = d.handle(Event::Tick, t + MIN + SETTLE);
        assert!(matches!(&fx[..], [Effect::ShowNowPlaying { scene, .. }] if scene == "c"));
    }

    #[test]
    fn playback_that_ends_before_the_settle_delay_changes_nothing() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(2)), t0);
        done(&mut d, &fx, t0);
        d.handle(Event::NowPlaying(Some(SceneInfo::new("a"))), t0);
        assert!(
            d.handle(Event::NowPlaying(None), t0 + Duration::from_secs(1))
                .is_empty()
        );
        assert_eq!(d.next_wakeup(), Some(t0 + 15 * MIN));
    }

    #[test]
    fn show_now_waits_for_the_panel_then_shows_the_photo() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        let [Effect::ShowPhoto { request, .. }] = fx.as_slice() else {
            panic!("{fx:?}")
        };
        assert!(
            d.handle(Event::ShowNow("p2".into()), t0).is_empty(),
            "the panel is busy"
        );
        assert!(d.handle(Event::ShowNow("gone".into()), t0).is_empty());
        let fx = d.handle(
            Event::Refreshed {
                request: *request,
                ok: true,
            },
            t0,
        );
        assert_eq!(
            fx,
            [Effect::ShowPhoto {
                request: 2,
                photo: "p2".into()
            }]
        );
    }

    #[test]
    fn first_photo_shows_at_once_then_every_interval() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        assert_eq!(
            fx,
            [Effect::ShowPhoto {
                request: 1,
                photo: "p0".into()
            }]
        );
        assert_eq!(d.next_wakeup(), None, "no tick while the panel works");
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + 15 * MIN));
        let shown = run(&mut d, t0, 60 * MIN);
        let photos: Vec<&str> = shown.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(photos, ["p1", "p2", "p0", "p1"]);
        assert_eq!(shown[0].0, 15 * MIN);
        assert_eq!(shown[3].0, 60 * MIN);
    }

    #[test]
    fn shuffle_shows_each_photo_once_per_round() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Shuffle), 42);
        let photos = ids(5);
        let mut fx = d.handle(Event::Photos(photos.clone()), t0);
        let Effect::ShowPhoto { request, photo } = fx.remove(0) else {
            panic!("not a photo")
        };
        d.handle(Event::Refreshed { request, ok: true }, t0);
        let mut shown = vec![photo];
        shown.extend(run(&mut d, t0, 15 * MIN * 9).into_iter().map(|(_, p)| p));
        assert_eq!(shown.len(), 10);
        for round in shown.chunks(5) {
            let mut r = round.to_vec();
            r.sort();
            assert_eq!(r, photos, "each round has each photo once: {shown:?}");
        }
        assert!(
            shown.windows(2).all(|w| w[0] != w[1]),
            "no photo twice in a row"
        );
    }

    #[test]
    fn failed_refresh_retries_after_a_minute() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: false,
            },
            t0,
        );
        assert_eq!(d.current_photo(), None);
        assert_eq!(d.next_wakeup(), Some(t0 + RETRY_AFTER));
        let fx = d.handle(Event::Tick, t0 + RETRY_AFTER);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { request: 2, .. }]));
    }

    #[test]
    fn one_photo_shows_once() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Shuffle), 1);
        d.handle(Event::Photos(ids(1)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert!(run(&mut d, t0, 120 * MIN).is_empty());
    }

    #[test]
    fn deleting_the_current_photo_replaces_it_now() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(3)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        let t1 = t0 + 3 * MIN;
        let fx = d.handle(Event::Photos(vec!["p1".into(), "p2".into()]), t1);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { photo, .. }] if photo == "p1"));
    }

    #[test]
    fn next_photo_action_and_stale_reports() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(3)), t0);
        // A report for another request changes nothing.
        assert!(
            d.handle(
                Event::Refreshed {
                    request: 99,
                    ok: true
                },
                t0
            )
            .is_empty()
        );
        assert_eq!(d.next_wakeup(), None);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        let fx = d.handle(Event::NextPhoto, t0 + MIN);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { photo, .. }] if photo == "p1"));
    }

    #[test]
    fn a_new_interval_keeps_the_time_of_the_last_change() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        d.handle(
            Event::Slideshow(SlideshowSettings {
                interval: 5 * MIN,
                order: Order::Upload,
            }),
            t0 + MIN,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + 5 * MIN));
    }

    #[test]
    fn interval_has_a_minimum() {
        let t0 = Instant::now();
        let mut d = Director::new(
            SlideshowSettings {
                interval: Duration::from_secs(5),
                order: Order::Upload,
            },
            1,
        );
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + slideshow::MIN_INTERVAL));
    }
}

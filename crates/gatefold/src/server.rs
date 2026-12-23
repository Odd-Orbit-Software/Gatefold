//! `gatefold serve`: the HTTP API, the director loop and the workers.
//!
//! - The **director loop** (a tokio task) owns the [`Director`]. It sends
//!   frames to the panel worker and receives its reports.
//! - The **panel worker** (a thread) owns the panel.
//! - The **photo worker** (a thread) processes uploads.
//! - **HTTP** handlers change the store, then send a message to the director
//!   loop. After each message, the loop increments a change counter. The web
//!   UI receives the counter through `/api/v1/events` and then reads again.
//!
//! Every API route except `/api/v1/auth/*` needs a login session ([`auth`]).

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::Stream;
use gatefold_core::{Director, Effect, Event};
use gatefold_panel::worker::{Outcome, RefreshReport};
use gatefold_panel::{IndexedFrame, Panel, PanelProfile, PanelWorker, ShowRequest, gfb};
use gatefold_providers::{Control, ControlResult};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};

use crate::accounts::{Accounts, NowPlaying, StepReply, valid_account_id};
use crate::auth::{self, Auth, AuthError};
use crate::photos::{self, PhotoQueue};
use crate::store::{
    ButtonAction, DitherMode, Orientation, PhotoMeta, PhotoStatus, Settings, Store, valid_id,
};
use gatefold_panel::buttons::Button;

/// The largest photo upload.
pub const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;

pub struct ServeOptions {
    pub data: PathBuf,
    pub listen: SocketAddr,
    /// Read the side buttons (on the Pi, not with the simulator).
    pub buttons: bool,
}

// ------------------------------------------------------------ shared state

#[derive(Clone)]
pub struct AppState {
    store: Arc<Store>,
    queue: PhotoQueue,
    director: mpsc::UnboundedSender<Msg>,
    status: Arc<RwLock<Status>>,
    profile: Arc<PanelProfile>,
    auth: Arc<Auth>,
    accounts: Arc<Accounts>,
    /// Incremented after each change that the UI shows.
    changes: Arc<watch::Sender<u64>>,
    /// True when the server stops. Open event streams then end.
    stopping: watch::Receiver<bool>,
    updates: Arc<crate::update::Updater>,
}

/// The quiet-hours hold, as the UI sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quiet {
    #[default]
    Off,
    Photos,
    All,
}

/// The last push of a button, for the web UI.
#[derive(Clone, Debug, Serialize)]
pub struct ButtonPush {
    pub button: char,
    pub action: ButtonAction,
    /// Unix seconds.
    pub at: u64,
    /// False if the action cannot work now, for example play or pause for
    /// a service that Gatefold cannot control.
    pub done: bool,
    /// The push only closed the address screen.
    pub closed_address: bool,
    /// A player command is on its way to the service.
    pub pending: bool,
    /// For a player command: the service name, or why the command failed.
    pub note: Option<String>,
}

/// Start with a capital letter and end with a full stop.
fn sentence(s: &str) -> String {
    let s = s.trim().trim_end_matches('.');
    let mut c = s.chars();
    match c.next() {
        Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}

/// What the UI shows about the panel.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    /// The photo on the panel. While a now-playing scene shows, the photo
    /// that the scene interrupted.
    pub current_photo: Option<String>,
    /// True when the panel shows a now-playing scene.
    pub showing_now_playing: bool,
    /// Unix seconds of the last successful refresh.
    pub shown_at: Option<u64>,
    /// The refresh that the panel works on now.
    pub refreshing: Option<Refreshing>,
    /// Unix seconds of the next photo, if one is planned.
    pub next_photo_at: Option<u64>,
    pub last_refresh: Option<RefreshInfo>,
    /// Quiet hours: off, photos (the slideshow stops) or all.
    pub quiet: Quiet,
    /// Unix seconds when a button changed quiet hours until.
    pub quiet_until: Option<u64>,
    /// Unix seconds: a button stopped now playing until this time.
    pub photos_until: Option<u64>,
    /// Unix seconds: the address screen shows until this time.
    pub address_until: Option<u64>,
    pub last_button: Option<ButtonPush>,
    #[serde(skip)]
    frame: Option<(Arc<IndexedFrame>, Orientation)>,
    /// When the last refresh finished: the panel is slower after idle time.
    #[serde(skip)]
    last_finished: Option<Instant>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Refreshing {
    /// The photo, or empty for a now-playing scene.
    pub photo: String,
    pub now_playing: bool,
    /// Unix milliseconds.
    pub started_ms: u64,
    /// The expected time of this refresh, from the panel profile.
    pub expected_seconds: f32,
    pub speed: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct RefreshInfo {
    /// The photo, or empty for a now-playing scene.
    pub photo: String,
    pub now_playing: bool,
    pub ok: bool,
    pub skipped: bool,
    pub error: Option<String>,
    pub speed: &'static str,
    /// Total time of the refresh, and its parts (setup, SPI transfer, panel
    /// refresh), in seconds.
    pub seconds: f32,
    pub setup: f32,
    pub transfer: f32,
    pub refresh: f32,
    /// Seconds of idle time before the refresh (the panel is slower when cold).
    pub idle_before: Option<f32>,
}

enum Msg {
    Event(Event),
    /// The set of showable photos may be different now.
    PhotosChanged,
    SettingsChanged {
        orientation_changed: bool,
    },
    Report(RefreshReport),
    /// A push of a side button, or of its test in the web UI.
    Button(Button),
    /// Stop: complete the refresh in progress, then end the loop.
    Shutdown,
}

/// "Show photos" stops now playing for this time.
const SHOW_PHOTOS_FOR: Duration = Duration::from_secs(30 * 60);

/// A button shows the address screen for this long.
const ADDRESS_FOR: Duration = Duration::from_secs(5 * 60);

/// The scene key of the address screen starts with this.
const ADDRESS_KEY: &str = "address|";

/// The web addresses of the frame: an IP address for the QR code, and the
/// `.local` name. `None` when the frame has no network address.
fn web_addresses(listen: SocketAddr) -> Option<(String, Option<String>)> {
    let port = match listen.port() {
        80 => String::new(),
        p => format!(":{p}"),
    };
    let ip = if listen.ip().is_unspecified() {
        // A UDP connect sends no packet. It only selects the interface
        // of the default route, and gives its address.
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        socket.local_addr().ok()?.ip()
    } else {
        listen.ip()
    };
    let host = match ip {
        std::net::IpAddr::V6(v6) => format!("[{v6}]"),
        v4 => v4.to_string(),
    };
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && n != "localhost" && !ip.is_loopback())
        .map(|n| format!("http://{n}.local{port}"));
    Some((format!("http://{host}{port}"), name))
}

// ------------------------------------------------------------------- serve

pub async fn serve(options: ServeOptions, panel: Box<dyn Panel>) -> Result<()> {
    let (stop_tx, stop_rx) = watch::channel(false);
    let (state, director) = start(&options.data, options.listen, panel, stop_rx)?;
    if options.buttons {
        let tx = state.director.clone();
        let chip = gatefold_panel::hal::Wiring::default().gpio_chip;
        match gatefold_panel::buttons::spawn(&chip, state.profile.buttons, move |b| {
            let _ = tx.send(Msg::Button(b));
        }) {
            Ok(()) => tracing::info!("reading the buttons"),
            Err(e) => tracing::warn!("cannot read the buttons: {e}"),
        }
    }
    let listener = tokio::net::TcpListener::bind(options.listen)
        .await
        .with_context(|| format!("listening on {}", options.listen))?;
    tracing::info!("listening on http://{}", options.listen);
    if let Some(code) = state.auth.setup_code() {
        tracing::warn!(
            "no password is set. Open the web UI and enter the setup code {code} to set one"
        );
    }
    axum::serve(listener, router(state.clone()))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = stop_tx.send(true);
        })
        .await?;
    // The director loop waits for the panel: stopping it during a refresh can
    // latch the panel into a fault. (The panel worker holds a sender to the
    // loop, so the loop cannot wait for the channel to close.)
    tracing::info!("stopping; waiting for the panel to complete its refresh");
    state.accounts.stop_all();
    let _ = state.director.send(Msg::Shutdown);
    director.await?;
    Ok(())
}

/// Open the store, start the workers and the director loop.
fn start(
    data: &std::path::Path,
    listen: SocketAddr,
    panel: Box<dyn Panel>,
    stopping: watch::Receiver<bool>,
) -> Result<(AppState, tokio::task::JoinHandle<()>)> {
    let profile = Arc::new(panel.profile().clone());
    let store = Arc::new(Store::open(data)?);
    let auth = Arc::new(Auth::open(data)?);
    let changes = Arc::new(watch::channel(0u64).0);
    let accounts = Accounts::open(data, changes.clone())?;
    accounts.start_all();
    let (tx, rx) = mpsc::unbounded_channel();

    let photo_tx = tx.clone();
    let queue = photos::spawn(store.clone(), (*profile).clone(), move |_| {
        let _ = photo_tx.send(Msg::PhotosChanged);
    });
    let n = photos::requeue_stale(&store, &queue, &profile)?;
    if n > 0 {
        tracing::info!("{n} photos queued for processing");
    }

    let report_tx = tx.clone();
    // The panel keeps its picture with no power. Keep the hash of that
    // picture too, so that a restart (for example after an update) does not
    // draw the same scene again.
    let frame_file = data.join(PANEL_FRAME);
    let shown = std::fs::read_to_string(&frame_file)
        .ok()
        .and_then(|s| u64::from_str_radix(s.trim(), 16).ok());
    let worker = PanelWorker::spawn_after(panel, shown, move |report| {
        match &report.outcome {
            Outcome::Shown(_) => {
                let _ = std::fs::write(&frame_file, format!("{:016x}\n", report.frame_hash));
            }
            Outcome::Failed(_) => {
                let _ = std::fs::remove_file(&frame_file);
            }
            Outcome::Skipped => {}
        }
        let _ = report_tx.send(Msg::Report(report));
    });

    let status = Arc::new(RwLock::new(Status::default()));
    let update_changes = changes.clone();
    let updates = Arc::new(crate::update::Updater::new(
        data,
        crate::update::Updater::system_supports_updates(),
        move || update_changes.send_modify(|v| *v += 1),
    ));
    if updates.supported() {
        tokio::spawn(updates.clone().run(stopping.clone()));
    }
    let state = AppState {
        store: store.clone(),
        queue,
        director: tx,
        status: status.clone(),
        profile: profile.clone(),
        auth,
        accounts,
        changes: changes.clone(),
        stopping,
        updates,
    };
    let lp = Loop {
        store,
        worker,
        status,
        profile,
        accounts: state.accounts.clone(),
        pending: HashMap::new(),
        listen,
        photo_file: data.join(CURRENT_PHOTO),
    };
    let director = tokio::spawn(director_loop(rx, lp, changes));
    let _ = state.director.send(Msg::PhotosChanged);
    Ok((state, director))
}

async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("installing the SIGTERM handler");
        tokio::select! {
            _ = ctrl_c => {},
            _ = term.recv() => {},
        }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

// --------------------------------------------------------- director loop

struct Pending {
    /// The photo, or `None` for a now-playing scene.
    photo: Option<String>,
    frame: Arc<IndexedFrame>,
    orientation: Orientation,
}

/// What the director loop works with.
/// The hash of the frame on the panel, in hex. `gatefold panel` and
/// `gatefold photo show` delete it, because they change the panel.
pub const PANEL_FRAME: &str = "panel-frame";
/// The ID of the photo on the panel.
const CURRENT_PHOTO: &str = "current-photo";

struct Loop {
    store: Arc<Store>,
    worker: PanelWorker,
    status: Arc<RwLock<Status>>,
    profile: Arc<PanelProfile>,
    accounts: Arc<Accounts>,
    pending: HashMap<u64, Pending>,
    listen: SocketAddr,
    /// The photo on the panel, kept for a restart.
    photo_file: PathBuf,
}

/// Look at the accounts at least this often, so that the grace period of a
/// paused account ends on time.
const PLAYBACK_CHECK: Duration = Duration::from_secs(15);

async fn director_loop(
    mut rx: mpsc::UnboundedReceiver<Msg>,
    mut lp: Loop,
    changes: Arc<watch::Sender<u64>>,
) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut director = Director::new(lp.store.settings().director(), seed);
    let mut kept_photo = std::fs::read_to_string(&lp.photo_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(p) = &kept_photo {
        director.resume(p.clone());
    }
    let playback = lp.accounts.playback();
    let mut hold = gatefold_core::Hold::Off;
    // A button can start or stop quiet hours until the next end or start.
    let mut quiet_override: Option<(gatefold_core::Hold, jiff::Timestamp)> = None;
    let mut photos_until: Option<(Instant, u64)> = None;
    // The address screen: until when, and its scene key.
    let mut address: Option<(Instant, u64, String)> = None;
    // The address screen ended: draw the photo again, also in quiet hours.
    let mut address_ended = false;
    let mut check = tokio::time::interval(PLAYBACK_CHECK);
    check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let wakeup = director.next_wakeup();
        let far = Instant::now() + Duration::from_secs(3600);
        let msg = tokio::select! {
            m = rx.recv() => m,
            _ = playback.notified() => Some(Msg::Event(Event::Tick)),
            _ = check.tick() => Some(Msg::Event(Event::Tick)),
            _ = tokio::time::sleep_until(wakeup.unwrap_or(far).into()), if wakeup.is_some() => {
                Some(Msg::Event(Event::Tick))
            }
        };
        let Some(msg) = msg else { break };
        if matches!(msg, Msg::Shutdown) {
            break;
        }
        let now = Instant::now();
        let event = match msg {
            Msg::Event(e) => e,
            Msg::PhotosChanged => Event::Photos(lp.store.showable()),
            Msg::SettingsChanged {
                orientation_changed,
            } => {
                let effects =
                    director.handle(Event::Slideshow(lp.store.settings().director()), now);
                lp.apply(&mut director, effects).await;
                if orientation_changed && !director.showing_scene() {
                    Event::NextPhoto
                } else {
                    Event::Tick
                }
            }
            Msg::Button(button) => {
                let settings = lp.store.settings();
                let action = settings.buttons.action(button);
                // While the address screen shows, a push only closes it.
                let closed_address = address.is_some() && action != ButtonAction::None;
                if closed_address {
                    address = None;
                    address_ended = true;
                }
                let wall = jiff::Timestamp::now();
                let playing = lp
                    .accounts
                    .now_playing()
                    .filter(|_| director.showing_scene());
                let mut done = true;
                let mut note = None;
                // A player command: during now playing, next and previous
                // are for the track. Play or pause works for the account
                // that holds the screen, also while photos show.
                let media = match action {
                    _ if closed_address => None,
                    ButtonAction::Next => playing.as_ref().map(|p| (p, Control::Next)),
                    ButtonAction::Previous => playing.as_ref().map(|p| (p, Control::Previous)),
                    _ => None,
                };
                let held = lp.accounts.now_playing();
                let media = media.or_else(|| match action {
                    ButtonAction::PlayPause if !closed_address => {
                        held.as_ref().map(|p| (p, Control::PlayPause))
                    }
                    _ => None,
                });
                let pending = media.is_some();
                if let Some((np, control)) = media {
                    note = Some(np.provider_name.to_string());
                    let accounts = lp.accounts.clone();
                    let status = lp.status.clone();
                    let changes = changes.clone();
                    let (account, paused, service) =
                        (np.account.clone(), np.paused, np.provider_name);
                    let letter = button.letter();
                    tokio::spawn(async move {
                        let r = accounts.control(&account, control, paused).await;
                        let (done, note) = match r {
                            ControlResult::Done => (true, service.to_string()),
                            ControlResult::Unsupported => {
                                (false, format!("Gatefold cannot control {service} players."))
                            }
                            ControlResult::Failed(m) => (false, sentence(&m)),
                        };
                        if let Some(p) = status.write().expect("status lock").last_button.as_mut()
                            && p.button == letter
                            && p.pending
                        {
                            p.pending = false;
                            p.done = done;
                            p.note = Some(note);
                        }
                        changes.send_modify(|v| *v += 1);
                    });
                }
                let event = match action {
                    _ if closed_address || pending => Event::Tick,
                    ButtonAction::None => Event::Tick,
                    ButtonAction::Next | ButtonAction::Previous if playing.is_some() => Event::Tick,
                    ButtonAction::Next => Event::NextPhoto,
                    ButtonAction::Previous => Event::PreviousPhoto,
                    ButtonAction::PlayPause => {
                        done = false;
                        note = Some("Nothing plays now.".into());
                        Event::Tick
                    }
                    ButtonAction::Refresh => Event::Redraw,
                    ButtonAction::QuietStart => {
                        quiet_override = settings
                            .quiet
                            .next_end(wall)
                            .map(|t| (settings.quiet.quiet_hold(), t));
                        done = quiet_override.is_some();
                        Event::Tick
                    }
                    ButtonAction::QuietStop => {
                        let until = settings
                            .quiet
                            .next_start(wall)
                            .unwrap_or(wall + jiff::SignedDuration::from_hours(24));
                        quiet_override = Some((gatefold_core::Hold::Off, until));
                        Event::Tick
                    }
                    ButtonAction::ShowPhotos => {
                        // A second push ends the time early.
                        photos_until = match photos_until {
                            Some(_) => None,
                            None => Some((
                                now + SHOW_PHOTOS_FOR,
                                unix_now() + SHOW_PHOTOS_FOR.as_secs(),
                            )),
                        };
                        Event::Tick
                    }
                    ButtonAction::NextLayout | ButtonAction::Orientation => {
                        let mut new = settings.clone();
                        if action == ButtonAction::Orientation {
                            new.orientation = match new.orientation {
                                Orientation::Landscape => Orientation::Portrait,
                                Orientation::Portrait => Orientation::Landscape,
                            };
                        } else if let Some(np) = &playing {
                            // False: the panel has one layout for this kind.
                            done = new.next_layout(np.item.kind, &lp.profile);
                        } else {
                            done = false;
                        }
                        if new != settings {
                            match lp.store.set_settings(new.clone()) {
                                Ok(_) => {}
                                Err(e) => {
                                    tracing::warn!("cannot save the settings: {e:#}");
                                    done = false;
                                }
                            }
                        }
                        if action == ButtonAction::Orientation && !director.showing_scene() {
                            Event::Redraw
                        } else {
                            Event::Tick
                        }
                    }
                    ButtonAction::ShowAddress => match web_addresses(lp.listen) {
                        Some((url, other)) => {
                            let key = format!(
                                "{ADDRESS_KEY}{:?}|{url}|{}",
                                settings.orientation,
                                other.unwrap_or_default()
                            );
                            address =
                                Some((now + ADDRESS_FOR, unix_now() + ADDRESS_FOR.as_secs(), key));
                            Event::Tick
                        }
                        None => {
                            done = false;
                            Event::Tick
                        }
                    },
                };
                tracing::info!(button = %button.letter(), ?action, done, closed_address, "button");
                lp.status.write().expect("status lock").last_button = Some(ButtonPush {
                    button: button.letter(),
                    action,
                    at: unix_now(),
                    done,
                    closed_address,
                    pending,
                    note,
                });
                event
            }
            Msg::Shutdown => unreachable!("handled above"),
            Msg::Report(report) => {
                let ok = record_report(&report, &mut lp.pending, &lp.status);
                Event::Refreshed {
                    request: report.id,
                    ok,
                }
            }
        };
        // Quiet hours. The playback check wakes the loop every 15 s, so a
        // hold starts and ends on time.
        let wall = jiff::Timestamp::now();
        if quiet_override.is_some_and(|(_, until)| wall >= until) {
            quiet_override = None;
        }
        if photos_until.is_some_and(|(until, _)| now >= until) {
            photos_until = None;
        }
        if address.as_ref().is_some_and(|(until, _, _)| now >= *until) {
            address = None;
            address_ended = true;
        }
        // The address screen shows also in quiet hours: the owner asked.
        let new_hold = match quiet_override {
            _ if address.is_some() => gatefold_core::Hold::Off,
            Some((h, _)) => h,
            None => lp.store.settings().quiet.hold_at(wall),
        };
        if new_hold != hold {
            hold = new_hold;
            tracing::info!(?hold, "quiet hours changed");
            let effects = director.handle(Event::Hold(hold), now);
            lp.apply(&mut director, effects).await;
        }
        // The scene first: when something plays, it has the screen.
        let info = match &address {
            Some((_, _, key)) => Some(gatefold_core::SceneInfo::new(key.clone())),
            None => crate::scene::info(
                lp.accounts.now_playing().as_ref(),
                &lp.store.settings(),
                &lp.profile,
            )
            .filter(|_| photos_until.is_none()),
        };
        let scene_after = info.is_some();
        let effects = director.handle(Event::NowPlaying(info), now);
        lp.apply(&mut director, effects).await;
        // After the address screen, show the photo again. Quiet hours do not
        // stop this, so the code does not stay on the screen all night.
        let event = match event {
            Event::Tick if std::mem::take(&mut address_ended) && !scene_after => Event::Redraw,
            e => e,
        };
        address_ended = false;
        let effects = director.handle(event, now);
        lp.apply(&mut director, effects).await;
        if let Some(p) = director.current_photo()
            && kept_photo.as_deref() != Some(p.as_str())
        {
            let _ = std::fs::write(&lp.photo_file, format!("{p}\n"));
            kept_photo = Some(p.clone());
        }
        let next = director
            .next_wakeup()
            .filter(|_| !director.showing_scene())
            .map(|t| unix_now() + t.saturating_duration_since(Instant::now()).as_secs());
        {
            let mut st = lp.status.write().expect("status lock");
            st.next_photo_at = next;
            st.showing_now_playing = director.showing_scene();
            st.quiet = match hold {
                gatefold_core::Hold::Off => Quiet::Off,
                gatefold_core::Hold::Photos => Quiet::Photos,
                gatefold_core::Hold::All => Quiet::All,
            };
            st.quiet_until = quiet_override.map(|(_, t)| t.as_second().max(0) as u64);
            st.photos_until = photos_until.map(|(_, u)| u);
            st.address_until = address.as_ref().map(|(_, u, _)| *u);
        }
        changes.send_modify(|v| *v += 1);
    }
    let worker = lp.worker;
    tokio::task::spawn_blocking(move || worker.shutdown())
        .await
        .ok();
    tracing::info!("stopped");
}

impl Loop {
    /// Load a photo frame from its file.
    async fn photo_frame(&self, photo: &str, orientation: Orientation) -> Result<IndexedFrame> {
        let path = self
            .store
            .photo_dir(photo)
            .join(photos::frame_file(orientation));
        let check = self.profile.clone();
        tokio::task::spawn_blocking(move || -> Result<IndexedFrame> {
            let bytes = std::fs::read(&path)?;
            let (header, frame) = gfb::decode(&bytes)?;
            anyhow::ensure!(header.matches(&check), "the frame is stale");
            Ok(frame)
        })
        .await?
    }

    /// Draw the now-playing scene with this key, with its art: the current
    /// item, or the next item for an anticipated refresh.
    /// The frame for a scene key, and the kind of the item that it shows.
    async fn scene_frame(
        &self,
        key: &str,
    ) -> Result<(IndexedFrame, gatefold_providers::MediaKind)> {
        let now = self.accounts.now_playing().context("nothing plays now")?;
        let settings = self.store.settings();
        // If the state changed after the Director asked, draw what plays.
        let np = crate::scene::for_key(&now, key, &settings).unwrap_or(now);
        let art = if crate::scene::wants_wide(&np, &settings) {
            self.accounts.wide_art_for(&np.account, &np.item).await
        } else {
            self.accounts.art_for(&np.account, &np.item).await
        };
        let art = match art {
            Ok(a) => a,
            Err(e) => {
                tracing::warn!("cannot get the cover art: {e:#}");
                None
            }
        };
        let profile = self.profile.clone();
        let kind = np.item.kind;
        let frame = tokio::task::spawn_blocking(move || {
            crate::scene::render(
                &np,
                art.as_deref().map(|v| v.as_slice()),
                &settings,
                &profile,
            )
        })
        .await??;
        Ok((frame, kind))
    }

    /// Draw the address screen for its scene key.
    async fn address_frame(&self, key: &str) -> Result<IndexedFrame> {
        let mut parts = key.trim_start_matches(ADDRESS_KEY).splitn(3, '|');
        let (_, url, other) = (parts.next(), parts.next(), parts.next());
        let a = gatefold_render::address::Address {
            url: url.context("no address")?.to_string(),
            other: other.filter(|o| !o.is_empty()).map(str::to_string),
            minutes: (ADDRESS_FOR.as_secs() / 60) as u32,
        };
        let profile = self.profile.clone();
        let orientation = self.store.settings().orientation.render();
        Ok(tokio::task::spawn_blocking(move || {
            gatefold_render::address::render(&a, &profile, orientation)
        })
        .await?)
    }

    async fn run_effects(&mut self, effects: Vec<Effect>) -> Vec<u64> {
        let mut failed = Vec::new();
        for effect in effects {
            let settings = self.store.settings();
            let orientation = settings.orientation;
            let (request, photo, loaded, speed) = match effect {
                Effect::ShowPhoto { request, photo } => {
                    let f = self.photo_frame(&photo, orientation).await;
                    (request, Some(photo), f, settings.refresh.photos.panel())
                }
                Effect::ShowNowPlaying { request, scene } if scene.starts_with(ADDRESS_KEY) => {
                    let f = self.address_frame(&scene).await;
                    (request, None, f, settings.refresh.now_playing.panel())
                }
                Effect::ShowNowPlaying { request, scene } => {
                    let t = Instant::now();
                    let f = self.scene_frame(&scene).await;
                    tracing::info!(
                        ms = t.elapsed().as_millis() as u64,
                        "now-playing frame drawn"
                    );
                    let speed = match &f {
                        Ok((_, kind)) => settings.refresh.for_kind(*kind),
                        Err(_) => settings.refresh.now_playing,
                    };
                    (request, None, f.map(|(frame, _)| frame), speed.panel())
                }
            };
            match loaded {
                Ok(frame) => {
                    let frame = Arc::new(frame);
                    self.pending.insert(
                        request,
                        Pending {
                            photo: photo.clone(),
                            frame: frame.clone(),
                            orientation,
                        },
                    );
                    {
                        let mut s = self.status.write().expect("status lock");
                        let idle = s.last_finished.map(|t| t.elapsed());
                        s.refreshing = Some(Refreshing {
                            now_playing: photo.is_none(),
                            photo: photo.unwrap_or_default(),
                            started_ms: unix_now_ms(),
                            expected_seconds: self
                                .profile
                                .expected_refresh(speed, idle)
                                .as_secs_f32(),
                            speed: speed.name(),
                        });
                    }
                    self.worker.submit(ShowRequest {
                        id: request,
                        frame,
                        speed,
                        not_before: None,
                    });
                }
                Err(e) => {
                    match &photo {
                        Some(p) => tracing::warn!(photo = %p, "cannot load the frame: {e:#}"),
                        None => tracing::warn!("cannot draw the now-playing frame: {e:#}"),
                    }
                    record_failure(request, photo, e, &mut self.pending, &self.status);
                    failed.push(request);
                }
            }
        }
        failed
    }

    /// Give effects to `run_effects`. A request that failed before it
    /// reached the panel goes back to the Director as a failed refresh, so it
    /// tries again later.
    async fn apply(&mut self, director: &mut Director, mut effects: Vec<Effect>) {
        while !effects.is_empty() {
            let failed = self.run_effects(effects).await;
            effects = Vec::new();
            for request in failed {
                effects.extend(
                    director.handle(Event::Refreshed { request, ok: false }, Instant::now()),
                );
            }
        }
    }
}

fn record_failure(
    request: u64,
    photo: Option<String>,
    error: anyhow::Error,
    pending: &mut HashMap<u64, Pending>,
    status: &Arc<RwLock<Status>>,
) {
    pending.remove(&request);
    status.write().expect("status lock").last_refresh = Some(RefreshInfo {
        now_playing: photo.is_none(),
        photo: photo.unwrap_or_default(),
        ok: false,
        skipped: false,
        error: Some(format!("{error:#}")),
        speed: "",
        seconds: 0.0,
        setup: 0.0,
        transfer: 0.0,
        refresh: 0.0,
        idle_before: None,
    });
}

/// Update the status from a panel report. Returns true if the frame is on the
/// panel.
fn record_report(
    report: &RefreshReport,
    pending: &mut HashMap<u64, Pending>,
    status: &Arc<RwLock<Status>>,
) -> bool {
    let p = pending.remove(&report.id);
    let (ok, skipped, error, stats) = match &report.outcome {
        Outcome::Shown(stats) => (true, false, None, Some(stats.clone())),
        Outcome::Skipped => (true, true, None, None),
        Outcome::Failed(e) => (false, false, Some(e.clone()), None),
    };
    let secs = |f: fn(&gatefold_panel::RefreshStats) -> std::time::Duration| {
        stats.as_ref().map_or(0.0, |s| f(s).as_secs_f32())
    };
    let seconds = secs(|s| s.total);
    let mut s = status.write().expect("status lock");
    s.refreshing = None;
    s.last_finished = Some(report.finished);
    if let Some(p) = &p {
        if ok {
            if let Some(photo) = &p.photo {
                s.current_photo = Some(photo.clone());
            }
            s.shown_at = Some(unix_now());
            s.frame = Some((p.frame.clone(), p.orientation));
        }
        s.last_refresh = Some(RefreshInfo {
            now_playing: p.photo.is_none(),
            photo: p.photo.clone().unwrap_or_default(),
            ok,
            skipped,
            error: error.clone(),
            speed: report.speed.name(),
            seconds,
            setup: secs(|s| s.setup),
            transfer: secs(|s| s.transfer),
            refresh: secs(|s| s.refresh),
            idle_before: report.idle_before.map(|d| d.as_secs_f32()),
        });
    }
    match &error {
        Some(e) => tracing::warn!(request = report.id, "refresh failed: {e}"),
        None => tracing::info!(
            request = report.id,
            seconds,
            setup = secs(|s| s.setup),
            transfer = secs(|s| s.transfer),
            refresh = secs(|s| s.refresh),
            skipped,
            "refresh complete"
        ),
    }
    ok
}

fn unix_now() -> u64 {
    unix_now_ms() / 1000
}

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ------------------------------------------------------------------- HTTP

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/api/v1/state", get(get_state))
        .route("/api/v1/events", get(events))
        .route("/api/v1/settings", get(get_settings).patch(patch_settings))
        .route("/api/v1/time-zones", get(time_zones))
        .route(
            "/api/v1/photos",
            // No limit for the request: one request can have many photos.
            // `upload_photos` has a limit for each file.
            get(list_photos)
                .post(upload_photos)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/v1/photos/{id}",
            get(get_photo).patch(patch_photo).delete(delete_photo),
        )
        .route("/api/v1/photos/{id}/thumb.png", get(photo_thumb))
        .route("/api/v1/photos/{id}/source.jpg", get(photo_source))
        .route("/api/v1/photos/{id}/show", post(show_photo))
        .route("/api/v1/preview/current.png", get(preview_current))
        .route("/api/v1/actions/next-photo", post(next_photo))
        .route("/api/v1/actions/button/{button}", post(push_button))
        .route("/api/v1/accounts", get(list_accounts))
        .route("/api/v1/accounts/order", axum::routing::put(order_accounts))
        .route("/api/v1/accounts/link", post(link_start))
        .route(
            "/api/v1/accounts/link/{flow}",
            post(link_step).delete(link_cancel),
        )
        .route(
            "/api/v1/accounts/{id}",
            axum::routing::patch(patch_account).delete(delete_account),
        )
        .route("/api/v1/accounts/{id}/art", get(account_art))
        .route("/api/v1/update", get(get_update))
        .route("/api/v1/update/check", post(check_update))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_session_or_token,
        ));
    // A script with an API token cannot change the password or the tokens.
    let owner = Router::new()
        .route("/api/v1/auth/password", post(auth_password))
        .route("/api/v1/auth/logout", post(auth_logout))
        .route("/api/v1/tokens", get(list_tokens).post(create_token))
        .route("/api/v1/tokens/{id}", axum::routing::delete(revoke_token))
        .route("/api/v1/update/install", post(install_update))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_session,
        ));
    Router::new()
        .route("/api/v1/auth", get(auth_status))
        .route("/api/v1/auth/setup", post(auth_setup))
        .route("/api/v1/auth/login", post(auth_login))
        .merge(api)
        .merge(owner)
        .route("/", get(index_file))
        .route("/{file}", get(static_file))
        .route("/fonts/{file}", get(font_file))
        .fallback(api_not_found)
        .layer(middleware::from_fn(same_origin))
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

// ------------------------------------------------------------ middleware

/// Refuse a request without a valid session cookie.
async fn require_session(State(app): State<AppState>, request: Request, next: Next) -> Response {
    let ok = session_token(request.headers()).is_some_and(|t| app.auth.check(t));
    if ok {
        next.run(request).await
    } else {
        ApiError(StatusCode::UNAUTHORIZED, "log in first".into()).into_response()
    }
}

/// Accept a session cookie or an API token (`Authorization: Bearer`).
async fn require_session_or_token(
    State(app): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let session = session_token(headers).is_some_and(|t| app.auth.check(t));
    let token = || {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(auth::bearer_token)
            .is_some_and(|t| app.auth.check_token(t))
    };
    if session || token() {
        next.run(request).await
    } else {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "log in first, or send an API token".into(),
        )
        .into_response()
    }
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(auth::token_from_cookies)
}

/// Refuse a change from another site. The `SameSite=Strict` cookie also
/// stops this. This check is for old browsers.
async fn same_origin(request: Request, next: Next) -> Response {
    let safe = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    if !safe {
        let headers = request.headers();
        let cross_site = headers
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == "cross-site");
        let origin_host = headers
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .map(|o| o.split_once("://").map_or(o, |(_, h)| h));
        let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
        let other_origin = matches!((origin_host, host), (Some(o), Some(h)) if o != h);
        if cross_site || other_origin {
            return ApiError(StatusCode::FORBIDDEN, "request from another site".into())
                .into_response();
        }
    }
    next.run(request).await
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' blob: data:; style-src 'self'; \
             script-src 'self'; connect-src 'self'; font-src 'self'; \
             frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
}

// ------------------------------------------------------------ static files

/// The built web UI (`web/dist`), in the binary.
const STATIC: &[(&str, &str, &[u8])] = &[
    (
        "index.html",
        "text/html; charset=utf-8",
        include_bytes!("../../../web/dist/index.html"),
    ),
    (
        "app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../web/dist/app.js"),
    ),
    (
        "app.css",
        "text/css; charset=utf-8",
        include_bytes!("../../../web/dist/app.css"),
    ),
    (
        "icon.svg",
        "image/svg+xml",
        include_bytes!("../../../web/dist/icon.svg"),
    ),
];

const FONTS: &[(&str, &[u8])] = &[(
    "archivo-latin.woff2",
    include_bytes!("../../../web/dist/fonts/archivo-latin.woff2"),
)];

async fn index_file() -> Response {
    static_response("index.html")
}

async fn static_file(Path(file): Path<String>) -> Response {
    static_response(&file)
}

fn static_response(name: &str) -> Response {
    match STATIC.iter().find(|(n, _, _)| *n == name) {
        Some((_, mime, bytes)) => (
            [
                (header::CONTENT_TYPE, *mime),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            *bytes,
        )
            .into_response(),
        None => api_not_found_response(),
    }
}

async fn font_file(Path(file): Path<String>) -> Response {
    match FONTS.iter().find(|(n, _)| *n == file) {
        Some((_, bytes)) => (
            [
                (header::CONTENT_TYPE, "font/woff2"),
                (header::CACHE_CONTROL, "max-age=31536000, immutable"),
            ],
            *bytes,
        )
            .into_response(),
        None => api_not_found_response(),
    }
}

fn api_not_found_response() -> Response {
    ApiError(StatusCode::NOT_FOUND, "no such page".into()).into_response()
}

async fn api_not_found() -> Response {
    api_not_found_response()
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        tracing::warn!("request failed: {e:#}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

type ApiResult<T> = Result<T, ApiError>;

fn not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "no photo with this id".into())
}

fn check_id(id: &str) -> ApiResult<()> {
    if valid_id(id) {
        Ok(())
    } else {
        Err(not_found())
    }
}

// ------------------------------------------------------------------ login

#[derive(Serialize)]
struct AuthStatus {
    password_set: bool,
    logged_in: bool,
    min_password: usize,
}

async fn auth_status(State(app): State<AppState>, headers: HeaderMap) -> Json<AuthStatus> {
    Json(AuthStatus {
        password_set: app.auth.password_set(),
        logged_in: session_token(&headers).is_some_and(|t| app.auth.check(t)),
        min_password: auth::MIN_PASSWORD,
    })
}

#[derive(Deserialize)]
struct SetupBody {
    code: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

#[derive(Deserialize)]
struct PasswordBody {
    current: String,
    new: String,
}

fn auth_response(result: Result<String, AuthError>) -> Response {
    match result {
        Ok(token) => (
            StatusCode::NO_CONTENT,
            [(header::SET_COOKIE, auth::session_cookie(&token))],
        )
            .into_response(),
        Err(e) => auth_error(e).into_response(),
    }
}

fn auth_error(e: AuthError) -> ApiError {
    match e {
        AuthError::Denied => ApiError(
            StatusCode::UNAUTHORIZED,
            "the password is not correct".into(),
        ),
        AuthError::Wait(d) => ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            format!("too many wrong tries. Try again in {} s", d.as_secs() + 1),
        ),
        AuthError::Invalid(m) => ApiError(StatusCode::UNPROCESSABLE_ENTITY, m),
        AuthError::AlreadySet => ApiError(StatusCode::CONFLICT, "a password is set already".into()),
    }
}

async fn auth_setup(State(app): State<AppState>, Json(body): Json<SetupBody>) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        app.auth
            .setup(&body.code, &body.password)
            .map_err(|e| match e {
                AuthError::Denied => AuthError::Invalid(
                    "the setup code is not correct. Read it in the Gatefold log".into(),
                ),
                e => e,
            })
    })
    .await
    .unwrap_or(Err(AuthError::Denied));
    if result.is_ok() {
        tracing::info!("the owner password is set");
    }
    auth_response(result)
}

async fn auth_login(State(app): State<AppState>, Json(body): Json<LoginBody>) -> Response {
    let result = tokio::task::spawn_blocking(move || app.auth.login(&body.password))
        .await
        .unwrap_or(Err(AuthError::Denied));
    auth_response(result)
}

async fn auth_password(State(app): State<AppState>, Json(body): Json<PasswordBody>) -> Response {
    let result =
        tokio::task::spawn_blocking(move || app.auth.change_password(&body.current, &body.new))
            .await
            .unwrap_or(Err(AuthError::Denied));
    if result.is_ok() {
        tracing::info!("the owner password is changed. Other sessions are ended");
    }
    auth_response(result)
}

async fn auth_logout(State(app): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(t) = session_token(&headers) {
        app.auth.logout(t);
    }
    (
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, auth::clear_cookie())],
    )
        .into_response()
}

// ------------------------------------------------------------------ tokens

async fn list_tokens(State(app): State<AppState>) -> Json<Vec<auth::ApiToken>> {
    Json(app.auth.tokens())
}

#[derive(Deserialize)]
struct TokenBody {
    name: String,
}

/// Make an API token. The response has the secret. This is the only time
/// that Gatefold shows it.
async fn create_token(
    State(app): State<AppState>,
    Json(body): Json<TokenBody>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    let (token, secret) = app.auth.create_token(&body.name).map_err(auth_error)?;
    tracing::info!(token = %token.id, "API token made");
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "token": token, "secret": secret })),
    ))
}

async fn revoke_token(
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    if id.len() != 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(not_found());
    }
    if app.auth.revoke_token(&id)? {
        tracing::info!(token = %id, "API token revoked");
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

// ------------------------------------------------------------------ events

/// Server-sent events: `change` with a counter, after each change.
async fn events(
    State(app): State<AppState>,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let changes = app.changes.subscribe();
    let stopping = app.stopping.clone();
    let stream = futures_util::stream::unfold(
        (changes, stopping, true),
        |(mut changes, mut stopping, first)| async move {
            if !first {
                tokio::select! {
                    r = changes.changed() => r.ok()?,
                    _ = stopping.wait_for(|s| *s) => return None,
                }
            }
            if *stopping.borrow() {
                return None;
            }
            let v = *changes.borrow_and_update();
            let event = SseEvent::default().event("change").data(v.to_string());
            Some((Ok(event), (changes, stopping, false)))
        },
    );
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(20)))
}

#[derive(Serialize)]
struct StateResponse {
    version: &'static str,
    mode: &'static str,
    panel: PanelInfo,
    orientation: Orientation,
    #[serde(flatten)]
    status: Status,
    /// The catalogue number and name of the photo on the panel.
    current: Option<CurrentPhoto>,
    photos: PhotoCounts,
    /// The account with the screen, when one plays.
    now_playing: Option<NowPlaying>,
    accounts: usize,
    update: crate::update::View,
}

#[derive(Serialize)]
struct CurrentPhoto {
    id: String,
    number: u32,
    name: String,
}

#[derive(Serialize)]
struct PanelInfo {
    profile: &'static str,
    name: &'static str,
    width: u32,
    height: u32,
    /// The number of inks: 6 or 7.
    colours: usize,
    /// True for a small panel, 7.3" and smaller. It has fewer layouts.
    small: bool,
    /// The music layouts that the panel has, as the values of the `layout`
    /// setting. The panel shows Standard for a layout that is not here.
    music_layouts: Vec<&'static str>,
    /// The same for films and TV episodes, for audiobooks and for
    /// podcasts.
    video_layouts: &'static [crate::store::VideoLayout],
    audiobook_layouts: &'static [crate::store::AudiobookLayout],
    podcast_layouts: &'static [crate::store::PodcastLayout],
    /// Expected refresh times in seconds, one entry for each speed that the
    /// panel has.
    refresh_times: Vec<RefreshTimeInfo>,
}

#[derive(Serialize)]
struct RefreshTimeInfo {
    speed: &'static str,
    cold: f32,
    warm: f32,
}

#[derive(Serialize)]
struct PhotoCounts {
    total: usize,
    ready: usize,
    queued: usize,
    failed: usize,
}

async fn get_state(State(app): State<AppState>) -> Json<StateResponse> {
    let photos = app.store.photos();
    let count = |s: PhotoStatus| photos.iter().filter(|p| p.status == s).count();
    let status = app.status.read().expect("status lock").clone();
    let current = status
        .current_photo
        .as_ref()
        .and_then(|id| photos.iter().find(|p| &p.id == id))
        .map(|p| CurrentPhoto {
            id: p.id.clone(),
            number: p.number,
            name: p.name.clone(),
        });
    let now_playing = app.accounts.now_playing();
    Json(StateResponse {
        version: env!("CARGO_PKG_VERSION"),
        mode: if now_playing.is_some() {
            "now_playing"
        } else {
            "photos"
        },
        accounts: app.accounts.views().len(),
        update: app.updates.view(),
        now_playing,
        panel: PanelInfo {
            profile: app.profile.id,
            name: app.profile.name,
            width: app.profile.width,
            height: app.profile.height,
            colours: app.profile.palette.len(),
            small: gatefold_render::is_small(&app.profile),
            music_layouts: gatefold_render::nowplaying::Layout::for_panel(&app.profile)
                .iter()
                .map(|l| l.slug())
                .collect(),
            video_layouts: crate::store::VideoLayout::for_panel(&app.profile),
            audiobook_layouts: crate::store::AudiobookLayout::for_panel(&app.profile),
            podcast_layouts: crate::store::PodcastLayout::for_panel(&app.profile),
            refresh_times: app
                .profile
                .speeds()
                .into_iter()
                .map(|speed| {
                    let t = app.profile.refresh_times(speed);
                    RefreshTimeInfo {
                        speed: speed.name(),
                        cold: t.cold.as_secs_f32(),
                        warm: t.warm.as_secs_f32(),
                    }
                })
                .collect(),
        },
        orientation: app.store.settings().orientation,
        status,
        current,
        photos: PhotoCounts {
            total: photos.len(),
            ready: count(PhotoStatus::Ready),
            queued: count(PhotoStatus::Queued) + count(PhotoStatus::Processing),
            failed: count(PhotoStatus::Failed),
        },
    })
}

// -------------------------------------------------------------- updates

async fn get_update(State(app): State<AppState>) -> Json<crate::update::View> {
    Json(app.updates.view())
}

/// Ask GitHub now. The response comes after the check.
async fn check_update(State(app): State<AppState>) -> Json<crate::update::View> {
    app.updates.check().await;
    Json(app.updates.view())
}

#[derive(Deserialize)]
struct InstallBody {
    version: String,
}

/// Download, check and stage the release, then ask the helper to install
/// it. The response comes at once. The download continues.
async fn install_update(
    State(app): State<AppState>,
    Json(body): Json<InstallBody>,
) -> ApiResult<(StatusCode, Json<crate::update::View>)> {
    app.updates
        .install(&body.version)
        .map_err(|e| ApiError(StatusCode::CONFLICT, e))?;
    Ok((StatusCode::ACCEPTED, Json(app.updates.view())))
}

// ------------------------------------------------------------- accounts

#[derive(Serialize)]
struct ProviderInfo {
    slug: &'static str,
    name: &'static str,
}

async fn list_accounts(State(app): State<AppState>) -> Json<serde_json::Value> {
    let providers: Vec<ProviderInfo> = gatefold_providers::ProviderKind::ALL
        .iter()
        .map(|k| ProviderInfo {
            slug: k.slug(),
            name: k.name(),
        })
        .collect();
    Json(serde_json::json!({ "accounts": app.accounts.views(), "providers": providers }))
}

#[derive(Deserialize)]
struct OrderBody {
    ids: Vec<String>,
}

async fn order_accounts(
    State(app): State<AppState>,
    Json(body): Json<OrderBody>,
) -> ApiResult<StatusCode> {
    app.accounts
        .set_order(&body.ids)
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct LinkStart {
    provider: String,
    /// Link again: the account to replace.
    replace: Option<String>,
}

async fn link_start(
    State(app): State<AppState>,
    Json(body): Json<LinkStart>,
) -> ApiResult<Json<StepReply>> {
    let kind = gatefold_providers::ProviderKind::parse(&body.provider).ok_or_else(|| {
        ApiError(
            StatusCode::BAD_REQUEST,
            "Gatefold does not know this service.".into(),
        )
    })?;
    app.accounts
        .start_link(kind, body.replace)
        .await
        .map(Json)
        .map_err(|e| ApiError(StatusCode::BAD_GATEWAY, e))
}

#[derive(Deserialize)]
struct LinkInput {
    #[serde(default)]
    input: gatefold_providers::Input,
}

async fn link_step(
    State(app): State<AppState>,
    Path(flow): Path<String>,
    Json(body): Json<LinkInput>,
) -> ApiResult<Json<StepReply>> {
    if !valid_account_id(&flow) {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "no login with this id".into(),
        ));
    }
    app.accounts
        .step_link(&flow, &body.input)
        .await
        .map(Json)
        .map_err(|e| ApiError(StatusCode::GONE, e))
}

async fn link_cancel(State(app): State<AppState>, Path(flow): Path<String>) -> StatusCode {
    app.accounts.cancel_link(&flow).await;
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
struct AccountPatch {
    label: Option<String>,
    enabled: Option<bool>,
}

fn check_account(id: &str) -> ApiResult<()> {
    if valid_account_id(id) {
        Ok(())
    } else {
        Err(ApiError(
            StatusCode::NOT_FOUND,
            "no account with this id".into(),
        ))
    }
}

async fn patch_account(
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AccountPatch>,
) -> ApiResult<StatusCode> {
    check_account(&id)?;
    match app.accounts.update(&id, body.label, body.enabled) {
        Ok(true) => Ok(StatusCode::NO_CONTENT),
        Ok(false) => Err(ApiError(
            StatusCode::NOT_FOUND,
            "no account with this id".into(),
        )),
        Err(e) => Err(ApiError(StatusCode::BAD_REQUEST, format!("{e:#}"))),
    }
}

async fn delete_account(
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    check_account(&id)?;
    if app.accounts.remove(&id)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::NOT_FOUND,
            "no account with this id".into(),
        ))
    }
}

async fn account_art(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    check_account(&id)?;
    let bytes = app
        .accounts
        .art(&id)
        .await
        .map_err(|e| ApiError(StatusCode::BAD_GATEWAY, format!("{e:#}")))?
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no art".into()))?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "image/jpeg"
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        bytes.to_vec(),
    )
        .into_response())
}

async fn get_settings(State(app): State<AppState>) -> Json<Settings> {
    Json(app.store.settings())
}

/// The IANA time zones of the system, for the quiet-hours setting, and the
/// zone that the system uses.
async fn time_zones() -> Json<serde_json::Value> {
    let mut zones: Vec<String> = jiff::tz::db()
        .available()
        .map(|n| n.as_str().to_string())
        .filter(|n| {
            n == "UTC"
                || n.contains('/')
                    && !n.starts_with("Etc/")
                    && !n.starts_with("posix/")
                    && !n.starts_with("right/")
        })
        .collect();
    zones.sort();
    zones.dedup();
    let system = jiff::tz::TimeZone::system()
        .iana_name()
        .unwrap_or("UTC")
        .to_string();
    Json(serde_json::json!({ "system": system, "zones": zones }))
}

/// Merge a partial JSON object into the settings.
async fn patch_settings(
    State(app): State<AppState>,
    Json(patch): Json<serde_json::Value>,
) -> ApiResult<Json<Settings>> {
    let current = app.store.settings();
    let mut value = serde_json::to_value(&current).map_err(anyhow::Error::from)?;
    merge(&mut value, patch);
    let new: Settings = serde_json::from_value(value)
        .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    let old = app
        .store
        .set_settings(new.clone())
        .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))?;
    if old.frames_change(&new) {
        photos::requeue_all(&app.store, &app.queue)?;
        let _ = app.director.send(Msg::PhotosChanged);
    }
    let _ = app.director.send(Msg::SettingsChanged {
        orientation_changed: old.orientation != new.orientation,
    });
    Ok(Json(new))
}

fn merge(target: &mut serde_json::Value, patch: serde_json::Value) {
    match (target, patch) {
        (serde_json::Value::Object(t), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                merge(t.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (t, p) => *t = p,
    }
}

#[derive(Serialize)]
struct PhotoResponse {
    #[serde(flatten)]
    meta: PhotoMeta,
    thumb: Option<String>,
}

/// The folder of a file that is not yet a photo of the crate. When the
/// value goes away, the folder goes away, unless `keep` ran.
struct PartialUpload(Option<PathBuf>);

impl PartialUpload {
    fn keep(&mut self) {
        self.0 = None;
    }
}

impl Drop for PartialUpload {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// One photo in the answer to an upload.
#[derive(Serialize)]
struct UploadedPhoto {
    #[serde(flatten)]
    photo: PhotoResponse,
    /// True if the file was already in the crate. The photo is then the one
    /// in the crate, and the upload added nothing.
    duplicate: bool,
}

fn photo_response(meta: PhotoMeta) -> PhotoResponse {
    let thumb = (meta.status == PhotoStatus::Ready)
        .then(|| format!("/api/v1/photos/{}/thumb.png", meta.id));
    PhotoResponse { meta, thumb }
}

async fn list_photos(State(app): State<AppState>) -> Json<Vec<PhotoResponse>> {
    Json(app.store.photos().into_iter().map(photo_response).collect())
}

async fn get_photo(
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<PhotoResponse>> {
    check_id(&id)?;
    let meta = app.store.photo(&id).ok_or_else(not_found)?;
    Ok(Json(photo_response(meta)))
}

/// `multipart/form-data` with one or more `file` fields.
///
/// The limit is `MAX_UPLOAD_BYTES` for each file. The request has no limit.
/// Before version 1.6, the limit was for the request, and an upload of many
/// photos stopped in the middle. Then some browsers sent the request again,
/// and each time the first photos went into the crate again.
///
/// A file that is already in the crate adds nothing: the answer has the
/// photo in the crate, with `duplicate: true`. Thus a request that a
/// browser sends again does not make copies. A browser can send a request
/// again by itself when it does not get the answer.
async fn upload_photos(
    State(app): State<AppState>,
    mut form: Multipart,
) -> ApiResult<(StatusCode, Json<Vec<UploadedPhoto>>)> {
    use sha2::{Digest, Sha256};
    let mut added = Vec::new();
    let (mut bytes, mut duplicates) = (0usize, 0usize);
    while let Some(mut field) = form
        .next_field()
        .await
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let name = clean_name(field.file_name().unwrap_or("photo"));
        let (id, dir) = app.store.new_photo_dir()?;
        // If the upload stops, or the browser goes away, the part of the
        // file that is on the disk goes away too.
        let mut partial = PartialUpload(Some(dir.clone()));
        let result: ApiResult<(usize, String)> = async {
            let mut file = tokio::fs::File::create(dir.join("original"))
                .await
                .map_err(anyhow::Error::from)?;
            let mut size = 0usize;
            let mut hasher = Sha256::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.to_string()))?
            {
                size += chunk.len();
                if size > MAX_UPLOAD_BYTES {
                    return Err(ApiError(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        format!(
                            "{name} is larger than {} MB",
                            MAX_UPLOAD_BYTES / 1024 / 1024
                        ),
                    ));
                }
                hasher.update(&chunk);
                file.write_all(&chunk).await.map_err(anyhow::Error::from)?;
            }
            file.sync_all().await.map_err(anyhow::Error::from)?;
            if size == 0 {
                return Err(ApiError(
                    StatusCode::BAD_REQUEST,
                    format!("{name} is empty"),
                ));
            }
            Ok((size, crate::store::hex(&hasher.finalize())))
        }
        .await;
        let (size, sha256) = match result {
            Ok(done) => done,
            Err(e) => {
                tracing::warn!(
                    file = %name,
                    added = added.len() - duplicates,
                    duplicates,
                    "the upload stopped: {}",
                    e.1
                );
                if added.len() > duplicates {
                    let _ = app.director.send(Msg::PhotosChanged);
                }
                return Err(e);
            }
        };
        bytes += size;
        // The check can read a file of the crate, so it does not run on a
        // thread of the server.
        let (store, hash) = (app.store.clone(), sha256.clone());
        let existing =
            tokio::task::spawn_blocking(move || store.find_duplicate(&hash, size as u64))
                .await
                .map_err(anyhow::Error::from)??;
        if let Some(meta) = existing {
            duplicates += 1;
            added.push(UploadedPhoto {
                photo: photo_response(meta),
                duplicate: true,
            });
            continue;
        }
        let meta = app.store.add_photo(&id, &name, Some(sha256))?;
        partial.keep();
        app.queue.enqueue(&id)?;
        added.push(UploadedPhoto {
            photo: photo_response(meta),
            duplicate: false,
        });
    }
    if added.is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "send the photos as multipart fields named \"file\"".into(),
        ));
    }
    tracing::info!(
        files = added.len(),
        added = added.len() - duplicates,
        duplicates,
        bytes,
        "photos uploaded"
    );
    if duplicates == added.len() {
        // Nothing is new.
        return Ok((StatusCode::OK, Json(added)));
    }
    let _ = app.director.send(Msg::PhotosChanged);
    Ok((StatusCode::CREATED, Json(added)))
}

/// Keep only the last path part, and only printable characters.
fn clean_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let clean: String = base.chars().filter(|c| !c.is_control()).take(200).collect();
    if clean.trim().is_empty() {
        "photo".into()
    } else {
        clean
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhotoPatch {
    enabled: Option<bool>,
    name: Option<String>,
    focus: Option<FocusPatch>,
    /// `auto`, `pimoroni` or `gatefold` for this photo, or `null` to use the
    /// setting.
    #[serde(default, deserialize_with = "some_or_null")]
    dither: Option<Option<DitherMode>>,
}

/// A field that is missing gives `None`. A field with `null` gives
/// `Some(None)`.
fn some_or_null<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FocusPatch {
    landscape: Option<[f32; 2]>,
    portrait: Option<[f32; 2]>,
}

async fn patch_photo(
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(patch): Json<PhotoPatch>,
) -> ApiResult<Json<PhotoResponse>> {
    check_id(&id)?;
    let in_range = |f: &Option<[f32; 2]>| {
        f.is_none_or(|[x, y]| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y))
    };
    if let Some(f) = &patch.focus
        && !(in_range(&f.landscape) && in_range(&f.portrait))
    {
        return Err(ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            "focus values must be from 0 to 1".into(),
        ));
    }
    let refocus = patch
        .focus
        .as_ref()
        .is_some_and(|f| f.landscape.is_some() || f.portrait.is_some())
        || patch.dither.is_some();
    let meta = app
        .store
        .update_photo(&id, |m| {
            if let Some(e) = patch.enabled {
                m.enabled = e;
            }
            if let Some(n) = &patch.name {
                m.name = clean_name(n);
            }
            if let Some(d) = patch.dither {
                m.dither = d;
            }
            if let Some(f) = &patch.focus {
                if let Some(l) = f.landscape {
                    m.focus.landscape = l;
                }
                if let Some(p) = f.portrait {
                    m.focus.portrait = p;
                }
            }
            if refocus {
                m.status = PhotoStatus::Queued;
                m.error = None;
            }
        })?
        .ok_or_else(not_found)?;
    if refocus {
        app.queue.enqueue(&id)?;
    }
    let _ = app.director.send(Msg::PhotosChanged);
    Ok(Json(photo_response(meta)))
}

async fn delete_photo(
    State(app): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    check_id(&id)?;
    if !app.store.delete_photo(&id)? {
        return Err(not_found());
    }
    let _ = app.director.send(Msg::PhotosChanged);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ThumbQuery {
    orientation: Option<Orientation>,
    /// The photo's `prepared` time. With it, the URL names one version of the
    /// image, so the browser can keep it.
    v: Option<u64>,
}

async fn photo_thumb(
    State(app): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<ThumbQuery>,
) -> ApiResult<Response> {
    check_id(&id)?;
    let o = q.orientation.unwrap_or(app.store.settings().orientation);
    let path = app.store.photo_dir(&id).join(photos::thumb_file(o));
    let bytes = tokio::fs::read(path).await.map_err(|_| not_found())?;
    let cache = if q.v.is_some() {
        "private, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, cache),
        ],
        bytes,
    )
        .into_response())
}

async fn photo_source(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    check_id(&id)?;
    let path = app.store.photo_dir(&id).join(photos::SOURCE_FILE);
    let bytes = tokio::fs::read(path).await.map_err(|_| not_found())?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

async fn show_photo(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    check_id(&id)?;
    let meta = app.store.photo(&id).ok_or_else(not_found)?;
    if meta.status != PhotoStatus::Ready || !meta.enabled {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "this photo is not ready, or it is not in the slideshow".into(),
        ));
    }
    let _ = app.director.send(Msg::Event(Event::ShowNow(id)));
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
struct PreviewQuery {
    /// The width in pixels. Gatefold scales the frame with an averaging
    /// filter: a browser that scales the dithered frame itself can show
    /// moiré patterns.
    w: Option<u32>,
}

async fn preview_current(
    State(app): State<AppState>,
    Query(q): Query<PreviewQuery>,
) -> ApiResult<Response> {
    let frame = app.status.read().expect("status lock").frame.clone();
    let Some((frame, orientation)) = frame else {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "nothing is on the panel yet".into(),
        ));
    };
    let profile = app.profile.clone();
    let png = tokio::task::spawn_blocking(move || {
        let full = orientation.render().view_size(&profile).0;
        let image = match q.w.map(|w| w.max(160)) {
            Some(w) if w < full => {
                gatefold_render::thumbnail(&frame, &profile, orientation.render(), w)
            }
            _ => gatefold_render::preview(&frame, &profile, orientation.render()),
        };
        gatefold_render::png(&image)
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        png,
    )
        .into_response())
}

/// Do the action of a button, as if the owner pushed it. The web UI uses
/// this to test the settings, and scripts can use it.
async fn push_button(
    State(app): State<AppState>,
    Path(button): Path<String>,
) -> ApiResult<StatusCode> {
    let b = Button::parse(&button).ok_or_else(not_found)?;
    let _ = app.director.send(Msg::Button(b));
    Ok(StatusCode::ACCEPTED)
}

async fn next_photo(State(app): State<AppState>) -> StatusCode {
    let _ = app.director.send(Msg::Event(Event::NextPhoto));
    StatusCode::ACCEPTED
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn the_web_address_leaves_out_port_80() {
        let (url, name) = web_addresses("127.0.0.1:80".parse().unwrap()).unwrap();
        assert_eq!(url, "http://127.0.0.1");
        assert_eq!(name, None, "no .local name for a loopback address");
        let (url, _) = web_addresses("[fd00::1]:8080".parse().unwrap()).unwrap();
        assert_eq!(url, "http://[fd00::1]:8080");
    }

    async fn call(app: &Router, mut req: Request<Body>) -> (StatusCode, serde_json::Value) {
        if let Some(c) = COOKIE.get() {
            req.headers_mut().insert(header::COOKIE, c.parse().unwrap());
        }
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    static COOKIE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

    fn json(method: &str, uri: &str, body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn png_bytes() -> Vec<u8> {
        let img = image::RgbImage::from_fn(64, 48, |x, _| {
            if x < 32 {
                image::Rgb([200, 30, 30])
            } else {
                image::Rgb([30, 30, 200])
            }
        });
        gatefold_render::png(&img)
    }

    fn upload(name: &str, data: &[u8]) -> Request<Body> {
        upload_many(&[(name.to_string(), data.to_vec())])
    }

    /// One request with a `file` field for each file.
    fn upload_many(files: &[(String, Vec<u8>)]) -> Request<Body> {
        let boundary = "gatefold-test-boundary";
        let mut body = Vec::new();
        for (name, data) in files {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: image/png\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(data);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        Request::post("/api/v1/photos")
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn upload_processes_and_shows_the_photo() {
        let dir = tempfile::tempdir().unwrap();
        let sim = gatefold_panel::Simulator::new(
            PanelProfile::inky_impression_13(),
            dir.path().join("panel.png"),
        );
        let (_stop, stopping) = watch::channel(false);
        let (state, director) = start(
            &dir.path().join("data"),
            "127.0.0.1:8080".parse().unwrap(),
            Box::new(sim),
            stopping,
        )
        .unwrap();
        let app = router(state.clone());

        // Without a session, the API refuses.
        let get = |uri: &str| Request::get(uri).body(Body::empty()).unwrap();
        let (code, _) = call(&app, get("/api/v1/photos")).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        let (_, s) = call(&app, get("/api/v1/auth")).await;
        assert_eq!(s["password_set"], false);
        let code = state.auth.setup_code().unwrap();
        let res = app
            .clone()
            .oneshot(json(
                "POST",
                "/api/v1/auth/setup",
                serde_json::json!({"code": code, "password": "a long password"}),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
        COOKIE
            .set(cookie.split(';').next().unwrap().to_string())
            .unwrap();

        let (code, body) = call(&app, upload("../../evil/beach.png", &png_bytes())).await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
        let id = body[0]["id"].as_str().unwrap().to_string();
        assert_eq!(body[0]["name"], "beach.png", "the path part is removed");
        assert_eq!(body[0]["duplicate"], false);

        // A browser can send the same request again. The second upload of
        // the same file adds nothing and answers with the first photo.
        let (code, body) = call(&app, upload("beach copy.png", &png_bytes())).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        assert_eq!(body[0]["id"], id.as_str());
        assert_eq!(body[0]["duplicate"], true);
        let (_, list) = call(
            &app,
            Request::get("/api/v1/photos").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(list.as_array().unwrap().len(), 1);

        let mut shown = false;
        for _ in 0..600 {
            let (_, s) = call(
                &app,
                Request::get("/api/v1/state").body(Body::empty()).unwrap(),
            )
            .await;
            if s["current_photo"] == id.as_str() {
                shown = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(shown, "the photo must reach the panel");
        assert!(dir.path().join("panel.png").exists());

        let mut req = get("/api/v1/preview/current.png");
        req.headers_mut()
            .insert(header::COOKIE, COOKIE.get().unwrap().parse().unwrap());
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // A change from another site is refused.
        let mut req = json("POST", "/api/v1/actions/next-photo", serde_json::json!({}));
        req.headers_mut()
            .insert(header::ORIGIN, "http://evil.example".parse().unwrap());
        req.headers_mut()
            .insert(header::HOST, "gatefold.local:8080".parse().unwrap());
        let (code, _) = call(&app, req).await;
        assert_eq!(code, StatusCode::FORBIDDEN);

        let (code, _) = call(&app, upload("notes.txt", b"not an image")).await;
        assert_eq!(
            code,
            StatusCode::CREATED,
            "the worker decides; the upload is accepted"
        );
        let mut failed = false;
        for _ in 0..600 {
            let (_, list) = call(
                &app,
                Request::get("/api/v1/photos").body(Body::empty()).unwrap(),
            )
            .await;
            if list
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "notes.txt" && p["status"] == "failed")
            {
                failed = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(failed, "a file that is not an image must show as failed");

        let (code, _) = call(
            &app,
            Request::delete(format!("/api/v1/photos/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(code, StatusCode::NO_CONTENT);

        // API tokens: the session makes one. A script uses it for the API,
        // but not for the password or the tokens.
        let (code, body) = call(
            &app,
            json(
                "POST",
                "/api/v1/tokens",
                serde_json::json!({"name": "script"}),
            ),
        )
        .await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
        let secret = body["secret"].as_str().unwrap().to_string();
        let token_id = body["token"]["id"].as_str().unwrap().to_string();
        let bearer = |mut req: Request<Body>| {
            req.headers_mut().insert(
                header::AUTHORIZATION,
                format!("Bearer {secret}").parse().unwrap(),
            );
            let app = app.clone();
            async move { app.oneshot(req).await.unwrap().status() }
        };
        assert_eq!(bearer(get("/api/v1/state")).await, StatusCode::OK);
        assert_eq!(
            bearer(json(
                "POST",
                "/api/v1/actions/next-photo",
                serde_json::json!({})
            ))
            .await,
            StatusCode::ACCEPTED
        );
        assert_eq!(
            bearer(get("/api/v1/tokens")).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            bearer(json(
                "POST",
                "/api/v1/auth/password",
                serde_json::json!({"current": "x", "new": "yyyyyyyy"})
            ))
            .await,
            StatusCode::UNAUTHORIZED
        );
        // Updates: a token can read the state, but only the owner installs.
        assert_eq!(bearer(get("/api/v1/update")).await, StatusCode::OK);
        assert_eq!(
            bearer(json(
                "POST",
                "/api/v1/update/install",
                serde_json::json!({"version": "99.0.0"})
            ))
            .await,
            StatusCode::UNAUTHORIZED
        );
        // A computer cannot install updates, and the state says so.
        let (_, st) = call(&app, get("/api/v1/state")).await;
        assert_eq!(st["update"]["supported"], false);
        assert_eq!(st["update"]["current"], env!("CARGO_PKG_VERSION"));
        let (code, body) = call(
            &app,
            json(
                "POST",
                "/api/v1/update/install",
                serde_json::json!({"version": "99.0.0"}),
            ),
        )
        .await;
        assert_eq!(code, StatusCode::CONFLICT, "{body}");
        let (_, list) = call(&app, get("/api/v1/tokens")).await;
        assert_eq!(list[0]["name"], "script");
        assert!(list[0].get("hash").is_none(), "the list has no hash");
        let (code, _) = call(
            &app,
            Request::delete(format!("/api/v1/tokens/{token_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(code, StatusCode::NO_CONTENT);
        assert_eq!(bearer(get("/api/v1/state")).await, StatusCode::UNAUTHORIZED);

        // One request with many photos can be larger than the limit of one
        // file. Before version 1.6, such a request stopped in the middle.
        let before = {
            let (_, list) = call(&app, get("/api/v1/photos")).await;
            list.as_array().unwrap().len()
        };
        let part = MAX_UPLOAD_BYTES / 3 + 1024 * 1024;
        let files: Vec<(String, Vec<u8>)> = (0u8..4)
            .map(|i| (format!("large-{i}.jpg"), vec![i; part]))
            .collect();
        assert!(files.iter().map(|f| f.1.len()).sum::<usize>() > MAX_UPLOAD_BYTES + 1024 * 1024);
        let (code, body) = call(&app, upload_many(&files)).await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
        assert_eq!(body.as_array().unwrap().len(), 4);
        let (_, list) = call(&app, get("/api/v1/photos")).await;
        assert_eq!(list.as_array().unwrap().len(), before + 4);

        // One file that is too large: the answer is an error, and no part
        // of the file stays in the crate.
        let too_large = vec![(String::from("huge.jpg"), vec![9u8; MAX_UPLOAD_BYTES + 1])];
        let (code, body) = call(&app, upload_many(&too_large)).await;
        assert_eq!(code, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
        let folders = std::fs::read_dir(dir.path().join("data/photos"))
            .unwrap()
            .count();
        assert_eq!(folders, before + 4);

        let _ = state.director.send(Msg::Shutdown);
        director.await.unwrap();
    }

    #[tokio::test]
    async fn serves_the_web_ui_with_security_headers() {
        let dir = tempfile::tempdir().unwrap();
        let sim = gatefold_panel::Simulator::new(
            PanelProfile::inky_impression_13(),
            dir.path().join("panel.png"),
        );
        let (_stop, stopping) = watch::channel(false);
        let (state, director) = start(
            &dir.path().join("data"),
            "127.0.0.1:8080".parse().unwrap(),
            Box::new(sim),
            stopping,
        )
        .unwrap();
        let app = router(state.clone());
        for (uri, mime) in [
            ("/", "text/html; charset=utf-8"),
            ("/app.js", "text/javascript; charset=utf-8"),
            ("/fonts/archivo-latin.woff2", "font/woff2"),
        ] {
            let res = app
                .clone()
                .oneshot(Request::get(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{uri}");
            assert_eq!(res.headers()[header::CONTENT_TYPE], mime, "{uri}");
            assert!(res.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        }
        let res = app
            .clone()
            .oneshot(Request::get("/nothing.js").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let _ = state.director.send(Msg::Shutdown);
        director.await.unwrap();
    }

    #[test]
    fn settings_patch_merges() {
        let mut v = serde_json::json!({"a": {"b": 1, "c": 2}, "d": 3});
        merge(&mut v, serde_json::json!({"a": {"c": 5}}));
        assert_eq!(v, serde_json::json!({"a": {"b": 1, "c": 5}, "d": 3}));
    }
}

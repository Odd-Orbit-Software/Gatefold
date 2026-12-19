//! `gatefold serve`: the HTTP API, the director loop and the workers.
//!
//! - The **director loop** (a tokio task) owns the [`Director`]. It sends
//!   frames to the panel worker and receives its reports.
//! - The **panel worker** (a thread) owns the panel.
//! - The **photo worker** (a thread) processes uploads.
//! - **HTTP** handlers change the store, then send a message to the director
//!   loop.
//!
//! There is no login yet. `serve` listens on 127.0.0.1 by default. The web UI
//! step adds the owner password (plan §7).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use gatefold_core::{Director, Effect, Event};
use gatefold_panel::worker::{Outcome, RefreshReport};
use gatefold_panel::{IndexedFrame, Panel, PanelProfile, PanelWorker, ShowRequest, gfb};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use crate::photos::{self, PhotoQueue};
use crate::store::{Orientation, PhotoMeta, PhotoStatus, Settings, Store, valid_id};

/// The largest photo upload.
pub const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;

pub struct ServeOptions {
    pub data: PathBuf,
    pub listen: SocketAddr,
}

// ------------------------------------------------------------ shared state

#[derive(Clone)]
pub struct AppState {
    store: Arc<Store>,
    queue: PhotoQueue,
    director: mpsc::UnboundedSender<Msg>,
    status: Arc<RwLock<Status>>,
    profile: Arc<PanelProfile>,
}

/// What the UI shows about the panel.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    /// The photo on the panel.
    pub current_photo: Option<String>,
    /// Unix seconds of the last successful refresh.
    pub shown_at: Option<u64>,
    /// The request that the panel works on now.
    pub refreshing: Option<String>,
    /// Seconds until the next photo, if one is planned.
    pub next_photo_in: Option<u64>,
    pub last_refresh: Option<RefreshInfo>,
    #[serde(skip)]
    frame: Option<(Arc<IndexedFrame>, Orientation)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RefreshInfo {
    pub photo: String,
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
    /// Stop: complete the refresh in progress, then end the loop.
    Shutdown,
}

// ------------------------------------------------------------------- serve

pub async fn serve(options: ServeOptions, panel: Box<dyn Panel>) -> Result<()> {
    let (state, director) = start(&options.data, panel)?;
    let listener = tokio::net::TcpListener::bind(options.listen)
        .await
        .with_context(|| format!("listening on {}", options.listen))?;
    if !options.listen.ip().is_loopback() {
        tracing::warn!(
            "listening on {} with no password. Anybody on the network can change this frame",
            options.listen
        );
    }
    tracing::info!("listening on http://{}", options.listen);
    axum::serve(listener, router(state.clone()))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    // The director loop waits for the panel: stopping it during a refresh can
    // latch the panel into a fault. (The panel worker holds a sender to the
    // loop, so the loop cannot wait for the channel to close.)
    tracing::info!("stopping; waiting for the panel to complete its refresh");
    let _ = state.director.send(Msg::Shutdown);
    director.await?;
    Ok(())
}

/// Open the store, start the workers and the director loop.
fn start(
    data: &std::path::Path,
    panel: Box<dyn Panel>,
) -> Result<(AppState, tokio::task::JoinHandle<()>)> {
    let profile = Arc::new(panel.profile().clone());
    let store = Arc::new(Store::open(data)?);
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
    let worker = PanelWorker::spawn(panel, move |report| {
        let _ = report_tx.send(Msg::Report(report));
    });

    let status = Arc::new(RwLock::new(Status::default()));
    let state = AppState {
        store: store.clone(),
        queue,
        director: tx,
        status: status.clone(),
        profile: profile.clone(),
    };
    let director = tokio::spawn(director_loop(rx, store, worker, status, profile));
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
    photo: String,
    frame: Arc<IndexedFrame>,
    orientation: Orientation,
}

async fn director_loop(
    mut rx: mpsc::UnboundedReceiver<Msg>,
    store: Arc<Store>,
    worker: PanelWorker,
    status: Arc<RwLock<Status>>,
    profile: Arc<PanelProfile>,
) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut director = Director::new(store.settings().director(), seed);
    let mut pending: HashMap<u64, Pending> = HashMap::new();
    loop {
        let wakeup = director.next_wakeup();
        let msg = match wakeup {
            Some(t) => {
                tokio::select! {
                    m = rx.recv() => m,
                    _ = tokio::time::sleep_until(t.into()) => Some(Msg::Event(Event::Tick)),
                }
            }
            None => rx.recv().await,
        };
        let Some(msg) = msg else { break };
        if matches!(msg, Msg::Shutdown) {
            break;
        }
        let now = Instant::now();
        let event = match msg {
            Msg::Event(e) => e,
            Msg::PhotosChanged => Event::Photos(store.showable()),
            Msg::SettingsChanged {
                orientation_changed,
            } => {
                let effects = director.handle(Event::Slideshow(store.settings().director()), now);
                apply(
                    &mut director,
                    effects,
                    &store,
                    &worker,
                    &profile,
                    &mut pending,
                    &status,
                )
                .await;
                if orientation_changed {
                    Event::NextPhoto
                } else {
                    Event::Tick
                }
            }
            Msg::Shutdown => unreachable!("handled above"),
            Msg::Report(report) => {
                let ok = record_report(&report, &mut pending, &status);
                Event::Refreshed {
                    request: report.id,
                    ok,
                }
            }
        };
        let effects = director.handle(event, now);
        apply(
            &mut director,
            effects,
            &store,
            &worker,
            &profile,
            &mut pending,
            &status,
        )
        .await;
        let mut s = status.write().expect("status lock");
        s.next_photo_in = director
            .next_wakeup()
            .map(|t| t.saturating_duration_since(Instant::now()).as_secs());
    }
    tokio::task::spawn_blocking(move || worker.shutdown())
        .await
        .ok();
    tracing::info!("stopped");
}

async fn run_effects(
    effects: Vec<Effect>,
    store: &Arc<Store>,
    worker: &PanelWorker,
    profile: &Arc<PanelProfile>,
    pending: &mut HashMap<u64, Pending>,
    status: &Arc<RwLock<Status>>,
) -> Vec<u64> {
    let mut failed = Vec::new();
    for effect in effects {
        let Effect::ShowPhoto { request, photo } = effect;
        let settings = store.settings();
        let orientation = settings.orientation;
        let path = store
            .photo_dir(&photo)
            .join(photos::frame_file(orientation));
        let profile = profile.clone();
        let loaded = tokio::task::spawn_blocking(move || -> Result<IndexedFrame> {
            let bytes = std::fs::read(&path)?;
            let (header, frame) = gfb::decode(&bytes)?;
            anyhow::ensure!(header.matches(&profile), "the frame is stale");
            Ok(frame)
        })
        .await
        .map_err(anyhow::Error::from)
        .and_then(|r| r);
        match loaded {
            Ok(frame) => {
                let frame = Arc::new(frame);
                pending.insert(
                    request,
                    Pending {
                        photo: photo.clone(),
                        frame: frame.clone(),
                        orientation,
                    },
                );
                status.write().expect("status lock").refreshing = Some(photo);
                worker.submit(ShowRequest {
                    id: request,
                    frame,
                    speed: settings.refresh.photos.panel(),
                    not_before: None,
                });
            }
            Err(e) => {
                tracing::warn!(photo = %photo, "cannot load the frame: {e:#}");
                record_failure(request, photo, e, pending, status);
                failed.push(request);
            }
        }
    }
    failed
}

/// Give effects to `run_effects`. A request that failed before it reached
/// the panel goes back to the Director as a failed refresh, so it tries
/// again later.
async fn apply(
    director: &mut Director,
    mut effects: Vec<Effect>,
    store: &Arc<Store>,
    worker: &PanelWorker,
    profile: &Arc<PanelProfile>,
    pending: &mut HashMap<u64, Pending>,
    status: &Arc<RwLock<Status>>,
) {
    while !effects.is_empty() {
        let failed = run_effects(effects, store, worker, profile, pending, status).await;
        effects = Vec::new();
        for request in failed {
            effects
                .extend(director.handle(Event::Refreshed { request, ok: false }, Instant::now()));
        }
    }
}

fn record_failure(
    request: u64,
    photo: String,
    error: anyhow::Error,
    pending: &mut HashMap<u64, Pending>,
    status: &Arc<RwLock<Status>>,
) {
    pending.remove(&request);
    status.write().expect("status lock").last_refresh = Some(RefreshInfo {
        photo,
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
    if let Some(p) = &p {
        if ok {
            s.current_photo = Some(p.photo.clone());
            s.shown_at = Some(unix_now());
            s.frame = Some((p.frame.clone(), p.orientation));
        }
        s.last_refresh = Some(RefreshInfo {
            photo: p.photo.clone(),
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ------------------------------------------------------------------- HTTP

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/v1/state", get(get_state))
        .route("/api/v1/settings", get(get_settings).patch(patch_settings))
        .route(
            "/api/v1/photos",
            get(list_photos)
                .post(upload_photos)
                .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES + 1024 * 1024)),
        )
        .route(
            "/api/v1/photos/{id}",
            get(get_photo).patch(patch_photo).delete(delete_photo),
        )
        .route("/api/v1/photos/{id}/thumb.png", get(photo_thumb))
        .route("/api/v1/preview/current.png", get(preview_current))
        .route("/api/v1/actions/next-photo", post(next_photo))
        .with_state(state)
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

async fn index() -> Html<&'static str> {
    Html(
        "<!doctype html><meta charset=utf-8><title>Gatefold</title>\
         <p>Gatefold is running. The web UI comes in the next step. \
         The API is at <code>/api/v1/</code>.",
    )
}

#[derive(Serialize)]
struct StateResponse {
    mode: &'static str,
    panel: PanelInfo,
    orientation: Orientation,
    #[serde(flatten)]
    status: Status,
    photos: PhotoCounts,
}

#[derive(Serialize)]
struct PanelInfo {
    profile: &'static str,
    name: &'static str,
    width: u32,
    height: u32,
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
    Json(StateResponse {
        mode: "photos",
        panel: PanelInfo {
            profile: app.profile.id,
            name: app.profile.name,
            width: app.profile.width,
            height: app.profile.height,
        },
        orientation: app.store.settings().orientation,
        status: app.status.read().expect("status lock").clone(),
        photos: PhotoCounts {
            total: photos.len(),
            ready: count(PhotoStatus::Ready),
            queued: count(PhotoStatus::Queued) + count(PhotoStatus::Processing),
            failed: count(PhotoStatus::Failed),
        },
    })
}

async fn get_settings(State(app): State<AppState>) -> Json<Settings> {
    Json(app.store.settings())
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
async fn upload_photos(
    State(app): State<AppState>,
    mut form: Multipart,
) -> ApiResult<(StatusCode, Json<Vec<PhotoResponse>>)> {
    let mut added = Vec::new();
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
        let result: ApiResult<()> = async {
            let mut file = tokio::fs::File::create(dir.join("original"))
                .await
                .map_err(anyhow::Error::from)?;
            let mut size = 0usize;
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
                file.write_all(&chunk).await.map_err(anyhow::Error::from)?;
            }
            file.sync_all().await.map_err(anyhow::Error::from)?;
            if size == 0 {
                return Err(ApiError(
                    StatusCode::BAD_REQUEST,
                    format!("{name} is empty"),
                ));
            }
            Ok(())
        }
        .await;
        if let Err(e) = result {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(e);
        }
        let meta = app.store.add_photo(&id, &name)?;
        app.queue.enqueue(&id)?;
        added.push(photo_response(meta));
    }
    if added.is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "send the photos as multipart fields named \"file\"".into(),
        ));
    }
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
        .is_some_and(|f| f.landscape.is_some() || f.portrait.is_some());
    let meta = app
        .store
        .update_photo(&id, |m| {
            if let Some(e) = patch.enabled {
                m.enabled = e;
            }
            if let Some(n) = &patch.name {
                m.name = clean_name(n);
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
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        bytes,
    )
        .into_response())
}

async fn preview_current(State(app): State<AppState>) -> ApiResult<Response> {
    let frame = app.status.read().expect("status lock").frame.clone();
    let Some((frame, orientation)) = frame else {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "nothing is on the panel yet".into(),
        ));
    };
    let profile = app.profile.clone();
    let png = tokio::task::spawn_blocking(move || {
        gatefold_render::png(&gatefold_render::preview(
            &frame,
            &profile,
            orientation.render(),
        ))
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

    async fn call(app: &Router, req: Request<Body>) -> (StatusCode, serde_json::Value) {
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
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
        let boundary = "gatefold-test-boundary";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(data);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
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
        let (state, director) = start(&dir.path().join("data"), Box::new(sim)).unwrap();
        let app = router(state.clone());

        let (code, body) = call(&app, upload("../../evil/beach.png", &png_bytes())).await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
        let id = body[0]["id"].as_str().unwrap().to_string();
        assert_eq!(body[0]["name"], "beach.png", "the path part is removed");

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

        let res = app
            .clone()
            .oneshot(
                Request::get("/api/v1/preview/current.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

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

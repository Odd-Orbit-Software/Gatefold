//! The photo worker: one thread that processes uploaded photos, one at a
//! time. It decodes each photo once, then writes the frame and the thumbnail
//! for both orientations.
//!
//! One at a time is a rule: a 12 MP JPEG needs approximately 155 MB during
//! decoding, and the Pi Zero 2 W has 512 MB of RAM.

use std::sync::Arc;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};

use anyhow::{Context, Result};
use gatefold_panel::{PanelProfile, gfb};
use gatefold_render::Fit;

use crate::store::{FitMode, Orientation, PhotoStatus, Store, write_atomic};

/// The width of the UI thumbnails.
pub const THUMB_WIDTH: u32 = 320;

/// The most photos that can wait for processing.
const QUEUE_LIMIT: usize = 1000;

#[derive(Clone)]
pub struct PhotoQueue {
    tx: SyncSender<String>,
}

impl PhotoQueue {
    /// Add a photo to the queue. Its status must already be `Queued`.
    pub fn enqueue(&self, id: &str) -> Result<()> {
        match self.tx.try_send(id.to_string()) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => anyhow::bail!("the processing queue is full"),
            Err(TrySendError::Disconnected(_)) => anyhow::bail!("the photo worker stopped"),
        }
    }
}

/// The whole photo for the focus point editor, in JPEG.
pub const SOURCE_FILE: &str = "source.jpg";
pub const SOURCE_LONG_SIDE: u32 = 1200;

/// Start the worker. `on_change` runs on the worker thread when it starts a
/// photo and when it is done.
pub fn spawn(
    store: Arc<Store>,
    profile: PanelProfile,
    on_change: impl Fn(&str) + Send + 'static,
) -> PhotoQueue {
    let (tx, rx) = sync_channel::<String>(QUEUE_LIMIT);
    std::thread::Builder::new()
        .name("photo-worker".into())
        .spawn(move || {
            for id in rx {
                let started = std::time::Instant::now();
                on_change(&id);
                match process(&store, &profile, &id) {
                    Ok(true) => tracing::info!(
                        photo = %id,
                        seconds = started.elapsed().as_secs_f32(),
                        "photo processed"
                    ),
                    Ok(false) => {} // deleted while it waited
                    Err(e) => {
                        tracing::warn!(photo = %id, "photo processing failed: {e:#}");
                        let message = format!("{e:#}");
                        let _ = store.update_photo(&id, |m| {
                            m.status = PhotoStatus::Failed;
                            m.error = Some(message);
                        });
                    }
                }
                on_change(&id);
            }
        })
        .expect("spawning the photo worker thread");
    PhotoQueue { tx }
}

/// Queue each photo that is not ready, or whose frames are missing or stale
/// (made for another profile or palette).
pub fn requeue_stale(store: &Store, queue: &PhotoQueue, profile: &PanelProfile) -> Result<usize> {
    let mut n = 0;
    for photo in store.photos() {
        let stale = match photo.status {
            PhotoStatus::Ready => {
                !store.photo_dir(&photo.id).join(SOURCE_FILE).exists()
                    || [Orientation::Landscape, Orientation::Portrait]
                        .into_iter()
                        .any(|o| !frame_is_current(store, &photo.id, o, profile))
            }
            PhotoStatus::Queued | PhotoStatus::Processing => true,
            PhotoStatus::Failed => false,
        };
        if stale {
            store.update_photo(&photo.id, |m| m.status = PhotoStatus::Queued)?;
            queue.enqueue(&photo.id)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Queue all photos again, for example after a fit or dither change.
pub fn requeue_all(store: &Store, queue: &PhotoQueue) -> Result<()> {
    for photo in store.photos() {
        store.update_photo(&photo.id, |m| {
            m.status = PhotoStatus::Queued;
            m.error = None;
        })?;
        queue.enqueue(&photo.id)?;
    }
    Ok(())
}

fn frame_is_current(store: &Store, id: &str, o: Orientation, profile: &PanelProfile) -> bool {
    let path = store.photo_dir(id).join(frame_file(o));
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 300];
    let n = std::io::Read::read(&mut f, &mut head).unwrap_or(0);
    gfb::read_header(&head[..n]).is_ok_and(|h| h.matches(profile))
}

pub fn frame_file(o: Orientation) -> String {
    format!("frame-{}.gfb", o.suffix())
}

pub fn thumb_file(o: Orientation) -> String {
    format!("thumb-{}.png", o.suffix())
}

/// Returns `Ok(false)` if the photo no longer exists.
fn process(store: &Store, profile: &PanelProfile, id: &str) -> Result<bool> {
    let Some(meta) = store.update_photo(id, |m| m.status = PhotoStatus::Processing)? else {
        return Ok(false);
    };
    let dir = store.photo_dir(id);
    let bytes = std::fs::read(dir.join("original")).context("reading the original")?;
    let image = gatefold_render::prepare(&bytes, profile)?;
    drop(bytes);
    let source = dir.join(SOURCE_FILE);
    if !source.exists() {
        let preview = gatefold_render::source_preview(&image, SOURCE_LONG_SIDE);
        write_atomic(&source, &gatefold_render::jpeg(&preview, 82))?;
    }
    let settings = store.settings();
    let colourfulness = gatefold_render::tone::colourfulness(&image);
    let method = meta
        .dither
        .unwrap_or(settings.dither)
        .resolve(colourfulness);
    let mut image = image;
    gatefold_render::tone::lift_shadows(&mut image, method.shadow_lift());
    for o in [Orientation::Landscape, Orientation::Portrait] {
        let fit = match settings.slideshow.fit {
            FitMode::Fill => Fit::Cover {
                focus: meta.focus.get(o),
            },
            FitMode::Fit => Fit::Contain {
                background: settings.slideshow.border,
            },
        };
        let frame = gatefold_render::render_view(&image, profile, o.render(), fit, method.render());
        let thumb = gatefold_render::thumbnail(&frame, profile, o.render(), THUMB_WIDTH);
        if !dir.exists() {
            return Ok(false);
        }
        write_atomic(&dir.join(frame_file(o)), &gfb::encode(&frame, profile))?;
        write_atomic(&dir.join(thumb_file(o)), &gatefold_render::png(&thumb))?;
    }
    let done = store.update_photo(id, |m| {
        m.status = PhotoStatus::Ready;
        m.error = None;
        m.colourfulness = Some(colourfulness);
        m.dither_used = Some(method);
        m.prepared = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
    })?;
    Ok(done.is_some())
}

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

/// The JPEG that `heif-dec` writes. The worker deletes it after it reads it.
const HEIF_TEMP: &str = "heif-decode.jpg";

/// `heif-dec` must finish in this time. A 48 MP photo takes about 20 s on
/// the Pi Zero 2 W.
const HEIF_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);

/// True if the file is HEIF (HEIC from a phone, or a HEIF still image):
/// an ISO media `ftyp` box with a HEIF brand.
pub fn is_heif(path: &std::path::Path) -> bool {
    let mut head = [0u8; 12];
    let ok = std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok();
    ok && heif_brand(&head)
}

fn heif_brand(head: &[u8]) -> bool {
    head.len() >= 12
        && &head[4..8] == b"ftyp"
        && matches!(
            &head[8..12],
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
        )
}

/// Decode a HEIF file with `heif-dec` (Debian package libheif-examples) into
/// a JPEG, and return its bytes. `heif-dec` applies the rotation of the
/// photo and sets the EXIF orientation of the JPEG to 1, so the photo is
/// not turned twice. It runs as a separate process, so its memory goes back
/// to the system when it stops.
fn heif_to_jpeg(input: &std::path::Path, temp: &std::path::Path) -> Result<Vec<u8>> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("heif-dec")
        .arg("--quiet")
        .args(["-q", "95"])
        .arg(input)
        .arg(temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                anyhow::anyhow!("HEIC photos need heif-dec. Install the libheif-examples package")
            }
            _ => anyhow::Error::from(e).context("starting heif-dec"),
        })?;
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > HEIF_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(temp);
            anyhow::bail!("heif-dec did not finish in {} s", HEIF_TIMEOUT.as_secs());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    if !status.success() {
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = std::io::Read::read_to_string(&mut e, &mut err);
        }
        let _ = std::fs::remove_file(temp);
        let err = err.lines().next().unwrap_or("").trim().to_string();
        anyhow::bail!("heif-dec cannot decode this photo: {err}");
    }
    let bytes = std::fs::read(temp).context("reading the decoded HEIC photo");
    let _ = std::fs::remove_file(temp);
    bytes
}

/// Returns `Ok(false)` if the photo no longer exists.
fn process(store: &Store, profile: &PanelProfile, id: &str) -> Result<bool> {
    let Some(meta) = store.update_photo(id, |m| m.status = PhotoStatus::Processing)? else {
        return Ok(false);
    };
    let dir = store.photo_dir(id);
    let original = dir.join("original");
    let bytes = if is_heif(&original) {
        heif_to_jpeg(&original, &dir.join(HEIF_TEMP))?
    } else {
        std::fs::read(&original).context("reading the original")?
    };
    let image = gatefold_render::prepare(&bytes, profile)?;
    drop(bytes);
    let source = dir.join(SOURCE_FILE);
    if !source.exists() {
        let preview = gatefold_render::source_preview(&image, SOURCE_LONG_SIDE);
        write_atomic(&source, &gatefold_render::jpeg(&preview, 82))?;
    }
    let settings = store.settings();
    let colourfulness = gatefold_render::tone::colourfulness(&image);
    let method = meta.dither.unwrap_or(settings.dither).resolve(
        colourfulness,
        gatefold_render::dither::pimoroni_colour_loss(&image, &profile.palette),
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_heif_brands() {
        let mut head = *b"\0\0\0\x18ftypheic";
        assert!(heif_brand(&head));
        head[8..12].copy_from_slice(b"mif1");
        assert!(heif_brand(&head));
        // AVIF and MP4 are not HEIF stills for heif-dec here.
        head[8..12].copy_from_slice(b"avif");
        assert!(!heif_brand(&head));
        head[8..12].copy_from_slice(b"isom");
        assert!(!heif_brand(&head));
        assert!(!heif_brand(b"\xff\xd8\xff\xe0JFIF"));
    }

    /// Needs heif-enc and heif-dec (libheif). Run with `--ignored`.
    #[test]
    #[ignore]
    fn heif_dec_decodes_a_photo() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("in.png");
        let img = image::RgbImage::from_pixel(60, 40, image::Rgb([200, 30, 30]));
        img.save(&png).unwrap();
        let heic = dir.path().join("in.heic");
        let ok = std::process::Command::new("heif-enc")
            .arg(&png)
            .arg("-o")
            .arg(&heic)
            .status()
            .unwrap();
        assert!(ok.success());
        assert!(is_heif(&heic));
        let bytes = heif_to_jpeg(&heic, &dir.path().join(HEIF_TEMP)).unwrap();
        let out =
            gatefold_render::decode(&bytes, &gatefold_render::DecodeLimits::for_target(30, 20))
                .unwrap();
        assert_eq!(out.dimensions(), (60, 40));
        assert!(!dir.path().join(HEIF_TEMP).exists());
    }
}

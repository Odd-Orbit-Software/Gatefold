//! Image pipeline and panel layouts for Gatefold.
//!
//! The photo pipeline has three steps:
//!
//! 1. [`decode`]: read JPEG, PNG or WebP bytes, apply the EXIF orientation and
//!    return sRGB pixels.
//! 2. [`fit`]: crop (cover, around a focus point) or letterbox (contain) the
//!    image to the size of the screen.
//! 3. [`dither`]: convert the pixels to the native colours of the panel
//!    palette.
//!
//! [`render_photo`] runs the three steps for one panel and orientation.

pub mod address;
pub mod book;
pub mod broadcast;
pub mod canvas;
pub mod cassette;
pub mod decode;
pub mod dither;
pub mod fit;
pub mod ink;
pub mod nowplaying;
pub mod shapes;
pub mod small;
mod small_books;
#[cfg(test)]
mod small_checks;
mod small_films;
mod small_kit;
mod small_music;
mod small_shows;
mod small_spoken;
mod small_tapes;
mod small_video;
pub mod spoken;
pub mod text;
pub mod tone;
pub mod video;

use gatefold_panel::{IndexedFrame, PanelProfile};
use image::RgbImage;

pub use decode::{DecodeLimits, decode};
pub use dither::{Dither, dither};
pub use fit::{Fit, fit};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("the file is not an image that Gatefold can read: {0}")]
    Unsupported(String),
    #[error("the image is too large: {width} × {height} px (limit {limit} px on each side)")]
    TooLarge { width: u32, height: u32, limit: u32 },
    #[error("decoding failed: {0}")]
    Decode(#[from] image::ImageError),
}

/// How the panel hangs on the wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    /// The long side is horizontal. The frame is the panel's native size.
    #[default]
    Landscape,
    /// The long side is vertical. The panel's native top edge is on the right
    /// when you look at the frame.
    Portrait,
}

impl Orientation {
    /// The size of the image that the viewer sees, for this panel.
    pub fn view_size(self, profile: &PanelProfile) -> (u32, u32) {
        match self {
            Self::Landscape => (profile.width, profile.height),
            Self::Portrait => (profile.height, profile.width),
        }
    }

    /// Turn an image in view coordinates into panel coordinates.
    pub fn to_panel(self, view: RgbImage) -> RgbImage {
        match self {
            Self::Landscape => view,
            // The viewer's top is the panel's right edge, so turn the view a
            // quarter turn anticlockwise to put it into panel rows.
            Self::Portrait => image::imageops::rotate270(&view),
        }
    }
}

/// True for the panels of 4" to 7.3". Their long side is 800 px at most.
/// A small panel uses the layouts of [`small`], because a layout for the
/// 13.3" panel at their scale gives text of 10 px.
pub fn is_small(profile: &PanelProfile) -> bool {
    profile.width.max(profile.height) < 1200
}

/// Decode a photo once, at a size that serves both orientations.
pub fn prepare(bytes: &[u8], profile: &PanelProfile) -> Result<RgbImage, RenderError> {
    decode(
        bytes,
        &DecodeLimits::for_target(profile.width, profile.height),
    )
}

/// Fit and dither a decoded photo for one orientation. The result is in
/// panel coordinates.
pub fn render_view(
    image: &RgbImage,
    profile: &PanelProfile,
    orientation: Orientation,
    how: Fit,
    method: Dither,
) -> IndexedFrame {
    let (w, h) = orientation.view_size(profile);
    let view = fit(image, w, h, how);
    let panel_rgb = orientation.to_panel(view);
    dither(&panel_rgb, &profile.palette, method)
}

/// Decode, fit and dither one photo for a panel.
pub fn render_photo(
    bytes: &[u8],
    profile: &PanelProfile,
    orientation: Orientation,
    how: Fit,
    method: Dither,
) -> Result<IndexedFrame, RenderError> {
    let image = prepare(bytes, profile)?;
    Ok(render_view(&image, profile, orientation, how, method))
}

/// The frame in the palette colours, as the viewer sees it (portrait frames
/// are turned back upright).
pub fn preview(frame: &IndexedFrame, profile: &PanelProfile, orientation: Orientation) -> RgbImage {
    let lut: [[u8; 3]; 16] =
        std::array::from_fn(|code| profile.rgb(code as u8).unwrap_or([255, 0, 255]));
    let mut raw = Vec::with_capacity(frame.pixels().len() * 3);
    for &code in frame.pixels() {
        raw.extend_from_slice(&lut[(code & 0x0f) as usize]);
    }
    let img = RgbImage::from_raw(frame.width(), frame.height(), raw).expect("size matches");
    match orientation {
        Orientation::Landscape => img,
        Orientation::Portrait => image::imageops::rotate90(&img),
    }
}

/// A small preview for the UI, `width` pixels wide. The dots average to the
/// colour that the panel shows from a distance.
pub fn thumbnail(
    frame: &IndexedFrame,
    profile: &PanelProfile,
    orientation: Orientation,
    width: u32,
) -> RgbImage {
    let full = preview(frame, profile, orientation);
    let height = (full.height() as u64 * width as u64 / full.width() as u64).max(1) as u32;
    image::imageops::resize(&full, width, height, image::imageops::FilterType::Triangle)
}

/// Encode an RGB image as PNG.
/// The whole photo, scaled so that its long side is at most `long_side`
/// pixels, for the focus point editor.
pub fn source_preview(image: &RgbImage, long_side: u32) -> RgbImage {
    let (w, h) = image.dimensions();
    let scale = long_side as f32 / w.max(h) as f32;
    if scale >= 1.0 {
        return image.clone();
    }
    let size = |v: u32| ((v as f32 * scale).round() as u32).max(1);
    image::imageops::resize(
        image,
        size(w),
        size(h),
        image::imageops::FilterType::Triangle,
    )
}

/// Encode as baseline JPEG.
pub fn jpeg(image: &RgbImage, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .encode_image(image)
        .expect("encoding a JPEG in memory");
    out
}

pub fn png(image: &RgbImage) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("PNG encoding to memory does not fail");
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gatefold_panel::Colour;

    #[test]
    fn portrait_preview_is_upright() {
        let profile = PanelProfile::inky_impression_13();
        // A portrait view: top half red, bottom half blue.
        let view = RgbImage::from_fn(1200, 1600, |_, y| {
            if y < 800 {
                image::Rgb([205, 36, 37])
            } else {
                image::Rgb([30, 29, 174])
            }
        });
        let frame = dither(
            &Orientation::Portrait.to_panel(view),
            &profile.palette,
            Dither::Nearest,
        );
        assert_eq!((frame.width(), frame.height()), (1600, 1200));
        let p = preview(&frame, &profile, Orientation::Portrait);
        assert_eq!((p.width(), p.height()), (1200, 1600));
        assert_eq!(
            p.get_pixel(600, 10).0,
            profile.rgb(Colour::Red.code()).unwrap()
        );
        assert_eq!(
            p.get_pixel(600, 1590).0,
            profile.rgb(Colour::Blue.code()).unwrap()
        );
    }
}

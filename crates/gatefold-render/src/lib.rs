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

pub mod decode;
pub mod dither;
pub mod fit;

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

/// Decode, fit and dither one photo for a panel.
pub fn render_photo(
    bytes: &[u8],
    profile: &PanelProfile,
    orientation: Orientation,
    how: Fit,
    method: Dither,
) -> Result<IndexedFrame, RenderError> {
    let (w, h) = orientation.view_size(profile);
    let limits = DecodeLimits::for_target(w, h);
    let image = decode(bytes, &limits)?;
    let view = fit(&image, w, h, how);
    drop(image);
    let panel_rgb = orientation.to_panel(view);
    Ok(dither(&panel_rgb, &profile.palette, method))
}

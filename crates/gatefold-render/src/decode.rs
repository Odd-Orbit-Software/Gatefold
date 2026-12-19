//! Decode image bytes into sRGB pixels with the EXIF orientation applied.
//!
//! The Pi Zero 2 W has 512 MB of RAM. A 48-megapixel phone photo needs
//! 144 MB as RGB, so the decoder refuses images above the limits. After
//! decoding, a large image is reduced in steps of two (a box filter, which
//! is fast) until it is at most twice the target size. The final resize in
//! [`crate::fit`] then works on a much smaller image.

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};

use crate::RenderError;

#[derive(Clone, Copy, Debug)]
pub struct DecodeLimits {
    /// The largest width or height that Gatefold accepts.
    pub max_side: u32,
    /// The decoder may allocate at most this number of bytes.
    pub max_alloc: u64,
    /// After decoding, halve the image while both sides stay at least twice
    /// these values.
    pub target: (u32, u32),
}

impl DecodeLimits {
    pub fn for_target(width: u32, height: u32) -> Self {
        Self {
            max_side: 12_000,
            max_alloc: 200 * 1024 * 1024,
            target: (width, height),
        }
    }
}

pub fn decode(bytes: &[u8], limits: &DecodeLimits) -> Result<RgbImage, RenderError> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| RenderError::Unsupported(e.to_string()))?;
    if reader.format().is_none() {
        return Err(RenderError::Unsupported("unknown format".into()));
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| RenderError::Unsupported(e.to_string()))?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > limits.max_side {
        return Err(RenderError::TooLarge {
            width,
            height,
            limit: limits.max_side,
        });
    }
    let mut image_limits = image::Limits::default();
    image_limits.max_alloc = Some(limits.max_alloc);
    image_limits.max_image_width = Some(limits.max_side);
    image_limits.max_image_height = Some(limits.max_side);
    decoder.set_limits(image_limits)?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let rgb = match image {
        DynamicImage::ImageRgb8(rgb) => rgb,
        other => other.to_rgb8(),
    };
    Ok(halve_while_large(rgb, limits.target))
}

/// Halve the image (2 × 2 box average) while each side stays at least twice
/// the target. The image keeps its aspect ratio within one pixel.
fn halve_while_large(mut img: RgbImage, target: (u32, u32)) -> RgbImage {
    // Compare against the target in the same orientation as the image.
    let (tw, th) = if (img.width() >= img.height()) == (target.0 >= target.1) {
        target
    } else {
        (target.1, target.0)
    };
    while img.width() / 2 >= tw * 2 && img.height() / 2 >= th * 2 {
        img = halve(&img);
    }
    img
}

fn halve(img: &RgbImage) -> RgbImage {
    let (w, h) = (img.width() / 2, img.height() / 2);
    let src = img.as_raw();
    let stride = img.width() as usize * 3;
    let mut out = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h as usize {
        let r0 = &src[(2 * y) * stride..];
        let r1 = &src[(2 * y + 1) * stride..];
        for x in 0..w as usize {
            let i = x * 6;
            for c in 0..3 {
                let sum = r0[i + c] as u16
                    + r0[i + 3 + c] as u16
                    + r1[i + c] as u16
                    + r1[i + 3 + c] as u16;
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    RgbImage::from_raw(w, h, out).expect("buffer size matches")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_stops_at_twice_the_target() {
        let img = RgbImage::from_pixel(8000, 6000, image::Rgb([10, 20, 30]));
        let out = halve_while_large(img, (1600, 1200));
        assert_eq!((out.width(), out.height()), (4000, 3000));
        assert_eq!(out.get_pixel(5, 5).0, [10, 20, 30]);
    }

    #[test]
    fn halving_uses_the_image_orientation() {
        // A portrait photo for a landscape target is compared as portrait.
        let img = RgbImage::new(3000, 4000);
        let out = halve_while_large(img, (1600, 1200));
        assert_eq!((out.width(), out.height()), (3000, 4000));
    }

    #[test]
    fn rejects_text() {
        let err = decode(b"hello", &DecodeLimits::for_target(16, 12)).unwrap_err();
        assert!(matches!(err, RenderError::Unsupported(_)));
    }
}

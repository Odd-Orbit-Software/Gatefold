//! Fit an image to the screen: cover (crop around a focus point) or contain
//! (letterbox on a solid colour).

use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// Fill the screen and crop the rest. `focus` is the point of the image
    /// (0.0–1.0 on each axis) that stays as near the centre as possible.
    Cover { focus: (f32, f32) },
    /// Show all of the image, centred, on a solid background.
    Contain { background: [u8; 3] },
}

impl Fit {
    pub const COVER_CENTRE: Self = Self::Cover { focus: (0.5, 0.5) };
}

pub fn fit(img: &RgbImage, width: u32, height: u32, how: Fit) -> RgbImage {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let (tw, th) = (width as f64, height as f64);
    match how {
        Fit::Cover { focus } => {
            let scale = (tw / iw).max(th / ih);
            let cw = (tw / scale).round().clamp(1.0, iw);
            let ch = (th / scale).round().clamp(1.0, ih);
            let fx = focus.0.clamp(0.0, 1.0) as f64 * iw;
            let fy = focus.1.clamp(0.0, 1.0) as f64 * ih;
            let x = (fx - cw / 2.0).clamp(0.0, iw - cw).round() as u32;
            let y = (fy - ch / 2.0).clamp(0.0, ih - ch).round() as u32;
            let crop = imageops::crop_imm(img, x, y, cw as u32, ch as u32).to_image();
            resize(&crop, width, height)
        }
        Fit::Contain { background } => {
            let scale = (tw / iw).min(th / ih);
            let w = (iw * scale).round().clamp(1.0, tw) as u32;
            let h = (ih * scale).round().clamp(1.0, th) as u32;
            let scaled = resize(img, w, h);
            let mut out = RgbImage::from_pixel(width, height, Rgb(background));
            imageops::replace(
                &mut out,
                &scaled,
                ((width - w) / 2) as i64,
                ((height - h) / 2) as i64,
            );
            out
        }
    }
}

fn resize(img: &RgbImage, width: u32, height: u32) -> RgbImage {
    if img.width() == width && img.height() == height {
        return img.clone();
    }
    imageops::resize(img, width, height, FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Left half red, right half blue.
    fn halves(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, _| {
            if x < w / 2 {
                Rgb([255, 0, 0])
            } else {
                Rgb([0, 0, 255])
            }
        })
    }

    #[test]
    fn cover_fills_the_target() {
        let out = fit(&halves(400, 100), 160, 120, Fit::COVER_CENTRE);
        assert_eq!((out.width(), out.height()), (160, 120));
    }

    #[test]
    fn cover_focus_selects_the_crop() {
        let img = halves(400, 100);
        let left = fit(&img, 120, 120, Fit::Cover { focus: (0.0, 0.5) });
        let right = fit(&img, 120, 120, Fit::Cover { focus: (1.0, 0.5) });
        assert_eq!(left.get_pixel(60, 60).0, [255, 0, 0]);
        assert_eq!(right.get_pixel(60, 60).0, [0, 0, 255]);
    }

    #[test]
    fn contain_letterboxes_on_the_background() {
        let out = fit(
            &halves(400, 100),
            160,
            120,
            Fit::Contain {
                background: [1, 2, 3],
            },
        );
        assert_eq!((out.width(), out.height()), (160, 120));
        assert_eq!(out.get_pixel(80, 2).0, [1, 2, 3]);
        assert_eq!(out.get_pixel(20, 60).0, [255, 0, 0]);
    }
}

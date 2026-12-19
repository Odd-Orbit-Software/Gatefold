//! Select panel inks from a cover.
//!
//! A layout that uses "one solid ink from the cover" asks [`inks`] for the
//! chromatic inks (red, yellow, green, blue) in order of how much of the
//! cover is near each one. Solid fields of one ink need no dithering, so they
//! give the strongest colour that the panel can show.

use gatefold_panel::Colour;
use image::RgbImage;
use image::imageops::{self, FilterType};

/// The four chromatic inks.
pub const CHROMATIC: [Colour; 4] = [Colour::Red, Colour::Yellow, Colour::Green, Colour::Blue];

/// An ink and its share of the cover (0–1, saturation-weighted).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkShare {
    pub ink: Colour,
    pub share: f32,
}

/// Below this share, a cover has no colour that is strong enough to set the
/// ink of a layout. A black-and-white cover then gets the layout's neutral.
pub const MIN_SHARE: f32 = 0.06;

/// The chromatic inks in order of their share of the cover, largest first.
pub fn inks(cover: &RgbImage) -> Vec<InkShare> {
    let small = imageops::resize(cover, 48, 48, FilterType::Triangle);
    let mut totals = [0.0f32; 4];
    let n = (small.width() * small.height()) as f32;
    for p in small.pixels() {
        let [r, g, b] = p.0.map(|v| v as f32 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        if max < 0.2 || chroma < 0.18 {
            continue;
        }
        let s = chroma / max;
        let hue = if max == r {
            60.0 * (((g - b) / chroma).rem_euclid(6.0))
        } else if max == g {
            60.0 * ((b - r) / chroma + 2.0)
        } else {
            60.0 * ((r - g) / chroma + 4.0)
        };
        let slot = match hue {
            h if !(18.0..=320.0).contains(&h) => 0, // red, magenta, crimson
            h if h < 38.0 => 0,                     // orange-red reads red
            h if h < 75.0 => 1,                     // orange-yellow, yellow
            h if h < 170.0 => 2,                    // yellow-green to teal
            _ => 3,                                 // cyan, blue, violet
        };
        totals[slot] += s * max;
    }
    let mut out: Vec<InkShare> = CHROMATIC
        .iter()
        .zip(totals)
        .map(|(&ink, t)| InkShare { ink, share: t / n })
        .collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}

/// The main ink of the cover, if one is strong enough.
pub fn main_ink(cover: &RgbImage) -> Option<Colour> {
    inks(cover)
        .first()
        .filter(|s| s.share >= MIN_SHARE)
        .map(|s| s.ink)
}

/// The colour of text on a field of `ink`: black or white.
pub fn text_on(ink: Colour) -> Colour {
    match ink {
        Colour::White | Colour::Yellow => Colour::Black,
        _ => Colour::White,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn a_red_cover_gives_red_and_grey_gives_none() {
        let mut img = RgbImage::from_pixel(100, 100, Rgb([200, 30, 40]));
        for x in 0..30 {
            for y in 0..100 {
                img.put_pixel(x, y, Rgb([20, 40, 200]));
            }
        }
        let i = inks(&img);
        assert_eq!(i[0].ink, Colour::Red);
        assert_eq!(i[1].ink, Colour::Blue);
        assert_eq!(
            main_ink(&RgbImage::from_pixel(10, 10, Rgb([128, 128, 128]))),
            None
        );
    }
}

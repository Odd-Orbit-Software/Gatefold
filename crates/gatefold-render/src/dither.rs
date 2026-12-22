//! Convert sRGB pixels to the native colours of a panel palette.
//!
//! - Error diffusion works in linear light, so a mix of black and white
//!   dots has the brightness of the grey that it replaces.
//! - The nearest palette colour is selected in the same linear space, split
//!   into luminance and two opponent colour axes. The selection and the
//!   error must use one space. Otherwise the threshold between two colours is
//!   not where the error expects it, and the tones come out wrong.
//! - Rows go left to right, then right to left (serpentine). This prevents
//!   the diagonal "worm" patterns of one direction only.
//! - Error diffusion first scales the image tones into the range of the
//!   palette, per channel, in linear light: image black becomes palette black
//!   and image white becomes palette white. The panel's white is darker than
//!   a screen's white. Without this step, all tones above the palette white
//!   become one flat white area, and saturated areas become flat patches.
//! - The diffused error is limited. Spectra 6 cannot show a colour outside
//!   its palette, and without a limit such an error would spread far across
//!   the image as streaks.

use gatefold_panel::IndexedFrame;
use gatefold_panel::profile::PaletteEntry;
use image::RgbImage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Dither {
    /// Gatefold's Floyd–Steinberg in linear light, with tone scaling, a
    /// colour weight and an error share of 0.95.
    FloydSteinberg,
    /// Atkinson: 6/8 of the error goes to six neighbours. Higher contrast and
    /// cleaner flat areas, but less detail in dark and light tones.
    Atkinson,
    /// The method of Pimoroni's `inky` library: Pillow's palette quantizer
    /// with Floyd–Steinberg. It works on the gamma-encoded sRGB values, with
    /// plain RGB distance, all of the error, rows left to right only, and no
    /// tone scaling. Compared with the default, dark areas get more light
    /// dots than their real brightness, so shadow detail stays visible. See
    /// [`pimoroni`]. The default: on the test images it gave smoother hue
    /// blends, no blotches and more shadow detail than `FloydSteinberg`.
    /// The comparison on the panel is still open.
    #[default]
    Pimoroni,
    /// No diffusion and no tone scaling: each pixel takes the nearest colour.
    /// Use this for flat graphics that already use only palette colours.
    Nearest,
}

/// Weight of a colour (opponent axis) difference against a luminance
/// difference when Gatefold selects the nearest palette colour. With a low
/// weight, a neutral grey often selects red, green or blue, because their
/// mix has the same luminance. The leftover colour error then pushes the
/// next pixels to the opposite colours, and the grey becomes coloured noise.
/// A higher weight keeps neutral areas in black and white dots. Colour areas
/// still select the nearest hue.
const CHROMA_WEIGHT: f32 = 2.0;

/// The part of the error that a pixel passes on. With all of it (1.0), an
/// error that the palette cannot resolve travels a long way: a measured case
/// on a test image changed a dark area more than 100 rows below its cause and
/// made it flat black. With 0.95, that area dithers the same with or without
/// the rows above it. The cost is a small loss of the darkest tones.
const ERROR_KEEP: f32 = 0.95;

/// The largest error (linear light, 0–1 scale) that one pixel passes on.
const ERROR_LIMIT: f32 = 0.35;

pub fn dither(img: &RgbImage, palette: &[PaletteEntry], method: Dither) -> IndexedFrame {
    let lut = srgb_to_linear_lut();
    let pal: Vec<PalColour> = palette
        .iter()
        .map(|e| {
            let lin = e.rgb.map(|c| lut[c as usize]);
            PalColour {
                code: e.colour.code(),
                linear: lin,
                opp: opponent(lin),
            }
        })
        .collect();
    assert!(!pal.is_empty(), "the palette has no colours");
    let tone = tone_luts(&lut, &pal, palette);

    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut codes = vec![0u8; w * h];
    let raw = img.as_raw();

    if method == Dither::Pimoroni {
        return pimoroni(img, palette);
    }
    if method == Dither::Nearest {
        for (i, px) in raw.chunks_exact(3).enumerate() {
            codes[i] = nearest(
                &pal,
                opponent([
                    lut[px[0] as usize],
                    lut[px[1] as usize],
                    lut[px[2] as usize],
                ]),
            )
            .code;
        }
        return IndexedFrame::from_codes(w as u32, h as u32, codes).expect("size matches");
    }

    // Error rows: the current row and the next two (Atkinson reaches two rows
    // down). Each row has two pixels of padding on each side.
    let pad = 2;
    let row_len = w + 2 * pad;
    let mut err = [
        vec![[0f32; 3]; row_len],
        vec![[0f32; 3]; row_len],
        vec![[0f32; 3]; row_len],
    ];

    for y in 0..h {
        let reverse = y % 2 == 1;
        let dir: isize = if reverse { -1 } else { 1 };
        for step in 0..w {
            let x = if reverse { w - 1 - step } else { step };
            let i = y * w + x;
            let px = &raw[i * 3..i * 3 + 3];
            let e = err[0][x + pad];
            let want = [
                (tone[0][px[0] as usize] + e[0]).clamp(0.0, 1.0),
                (tone[1][px[1] as usize] + e[1]).clamp(0.0, 1.0),
                (tone[2][px[2] as usize] + e[2]).clamp(0.0, 1.0),
            ];
            let chosen = nearest(&pal, opponent(want));
            codes[i] = chosen.code;
            let q = [
                ((want[0] - chosen.linear[0]) * ERROR_KEEP).clamp(-ERROR_LIMIT, ERROR_LIMIT),
                ((want[1] - chosen.linear[1]) * ERROR_KEEP).clamp(-ERROR_LIMIT, ERROR_LIMIT),
                ((want[2] - chosen.linear[2]) * ERROR_KEEP).clamp(-ERROR_LIMIT, ERROR_LIMIT),
            ];
            let xp = (x + pad) as isize;
            let mut spread = |row: usize, dx: isize, k: f32| {
                let cell = &mut err[row][(xp + dx * dir) as usize];
                for c in 0..3 {
                    cell[c] += q[c] * k;
                }
            };
            match method {
                Dither::FloydSteinberg => {
                    spread(0, 1, 7.0 / 16.0);
                    spread(1, -1, 3.0 / 16.0);
                    spread(1, 0, 5.0 / 16.0);
                    spread(1, 1, 1.0 / 16.0);
                }
                Dither::Atkinson => {
                    let k = 1.0 / 8.0;
                    spread(0, 1, k);
                    spread(0, 2, k);
                    spread(1, -1, k);
                    spread(1, 0, k);
                    spread(1, 1, k);
                    spread(2, 0, k);
                }
                Dither::Nearest | Dither::Pimoroni => unreachable!(),
            }
        }
        err.rotate_left(1);
        err[2].iter_mut().for_each(|c| *c = [0.0; 3]);
    }
    IndexedFrame::from_codes(w as u32, h as u32, codes).expect("size matches")
}

/// A port of Pillow's `ImagingConvert` "P" mode with Floyd–Steinberg
/// (`topalette` in `libImaging/Convert.c`), which `inky` 2.8.0 calls through
/// `Image.quantize(6, palette=..., dither=FLOYDSTEINBERG)`.
///
/// - Integer arithmetic on the 0–255 sRGB values. Each value plus its error is
///   clipped to 0–255.
/// - The error goes 7/16 right, 3/16 down-left, 5/16 down and 1/16
///   down-right, in Pillow's order of operations, so the integer rounding is
///   the same.
/// - Pillow finds the nearest colour through a cache of 4 × 4 × 4 cells: each
///   cell takes the palette entry nearest to its lowest corner, by squared
///   RGB distance. The first entry wins a tie. This port does the same.
/// - The palette order is the profile order (black, white, yellow, red, blue,
///   green), as in `inky`.
pub fn pimoroni(img: &RgbImage, palette: &[PaletteEntry]) -> IndexedFrame {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let pal: Vec<[i32; 3]> = palette.iter().map(|e| e.rgb.map(i32::from)).collect();
    let mut cache = vec![u8::MAX; 64 * 64 * 64];
    let mut nearest_index = |r: i32, g: i32, b: i32| -> usize {
        let slot = ((r >> 2) + (g >> 2) * 64 + (b >> 2) * 64 * 64) as usize;
        if cache[slot] == u8::MAX {
            let (cr, cg, cb) = (r & !3, g & !3, b & !3);
            let mut best = 0;
            let mut best_d = i32::MAX;
            for (i, p) in pal.iter().enumerate() {
                let d = (cr - p[0]).pow(2) + (cg - p[1]).pow(2) + (cb - p[2]).pow(2);
                if d < best_d {
                    best_d = d;
                    best = i;
                }
            }
            cache[slot] = best as u8;
        }
        cache[slot] as usize
    };
    let clip = |v: i32| v.clamp(0, 255);
    let raw = img.as_raw();
    let mut codes = vec![0u8; w * h];
    // Pillow's error buffer: (width + 1) cells of three channels.
    let mut errors = vec![0i32; (w + 1) * 3];
    for y in 0..h {
        let (mut r, mut r0, mut r1) = (0i32, 0i32, 0i32);
        let (mut g, mut g0, mut g1) = (0i32, 0i32, 0i32);
        let (mut b, mut b0, mut b1, mut b2) = (0i32, 0i32, 0i32, 0i32);
        let mut e = 0usize;
        for x in 0..w {
            let px = &raw[(y * w + x) * 3..(y * w + x) * 3 + 3];
            r = clip(px[0] as i32 + (r + errors[e + 3]) / 16);
            g = clip(px[1] as i32 + (g + errors[e + 4]) / 16);
            b = clip(px[2] as i32 + (b + errors[e + 5]) / 16);
            let i = nearest_index(r, g, b);
            codes[y * w + x] = palette[i].colour.code();
            r -= pal[i][0];
            g -= pal[i][1];
            b -= pal[i][2];
            // Pillow: "propagate errors (don't ask ;-)".
            b2 = b;
            for (v, v0, v1, slot) in [
                (&mut r, &mut r0, &mut r1, 0),
                (&mut g, &mut g0, &mut g1, 1),
                (&mut b, &mut b0, &mut b1, 2),
            ] {
                let v2 = *v;
                let d2 = *v + *v;
                *v += d2;
                errors[e + slot] = *v + *v0;
                *v += d2;
                *v0 = *v + *v1;
                *v1 = v2;
                *v += d2;
            }
            e += 3;
        }
        // Pillow ends each row with `e[0] = b0; e[1] = b1; e[2] = b2;`: it
        // stores blue values for all three channels in the spare cell. This
        // looks like a Pillow bug, but it is part of the method, so the port
        // keeps it. The last pixel of the next row reads this cell.
        errors[e] = b0;
        errors[e + 1] = b1;
        errors[e + 2] = b2;
    }
    IndexedFrame::from_codes(w as u32, h as u32, codes).expect("size matches")
}

/// The long side of the small copy that [`pimoroni_colour_loss`] reads.
const LOSS_SIDE: u32 = 96;
/// The side of one block of the small copy.
const LOSS_BLOCK: u32 = 8;
/// A block with less chroma than this (largest channel minus smallest, of
/// the mean sRGB value) has no colour to lose.
const LOSS_MIN_CHROMA: f32 = 40.0;
/// A block is lost when the result keeps less than this part of its chroma.
const LOSS_KEPT: f32 = 0.4;

/// The part (0 to 1) of an image where the Pimoroni method loses the colour:
/// the area has a colour, and the result is almost neutral.
///
/// The Pimoroni method clips each value plus its error to 0–255 and selects
/// the nearest ink by plain RGB distance. A light pink or magenta has more
/// red and more blue than the panel white. The error of the green channel
/// grows, but white stays the nearest ink also for a pure magenta
/// (255, 0, 255), and the clip removes the rest of the error. The area
/// becomes flat white. A cover with pink art on a pink ground was a white
/// square on the 13.3" panel (2026-12-22).
///
/// This dithers a copy of at most 96 pixels on its long side, and compares
/// the mean colour of each 8 × 8 block before and after.
pub fn pimoroni_colour_loss(img: &RgbImage, palette: &[PaletteEntry]) -> f32 {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return 0.0;
    }
    let step = (w.max(h) as f32 / LOSS_SIDE as f32).max(1.0);
    let (sw, sh) = (
        ((w as f32 / step) as u32).max(1),
        ((h as f32 / step) as u32).max(1),
    );
    let small = RgbImage::from_fn(sw, sh, |x, y| {
        let at = |v: u32, max: u32| (((v as f32 + 0.5) * step) as u32).min(max - 1);
        *img.get_pixel(at(x, w), at(y, h))
    });
    let out = pimoroni(&small, palette);
    let ink = |code: u8| {
        palette
            .iter()
            .find(|e| e.colour.code() == code)
            .map_or([0; 3], |e| e.rgb)
    };
    let bw = sw.div_ceil(LOSS_BLOCK) as usize;
    let bh = sh.div_ceil(LOSS_BLOCK) as usize;
    // For each block: the sums of the input, the sums of the result, and the
    // number of pixels.
    let mut blocks = vec![([0u32; 3], [0u32; 3], 0u32); bw * bh];
    for (i, (px, &code)) in small.pixels().zip(out.pixels()).enumerate() {
        let (x, y) = (i as u32 % sw, i as u32 / sw);
        let b = &mut blocks[(y / LOSS_BLOCK) as usize * bw + (x / LOSS_BLOCK) as usize];
        for (sum, v) in b.0.iter_mut().zip(px.0) {
            *sum += v as u32;
        }
        for (sum, v) in b.1.iter_mut().zip(ink(code)) {
            *sum += v as u32;
        }
        b.2 += 1;
    }
    let chroma = |sum: &[u32; 3], n: u32| {
        let max = *sum.iter().max().expect("three channels");
        let min = *sum.iter().min().expect("three channels");
        (max - min) as f32 / n as f32
    };
    let lost = blocks
        .iter()
        .filter(|(from, to, n)| {
            let before = chroma(from, *n);
            before >= LOSS_MIN_CHROMA && chroma(to, *n) < before * LOSS_KEPT
        })
        .count();
    lost as f32 / blocks.len() as f32
}

/// Per-channel tables from an sRGB value to linear light, scaled into the
/// range from the palette black to the palette white.
fn tone_luts(lut: &[f32; 256], pal: &[PalColour], entries: &[PaletteEntry]) -> [[f32; 256]; 3] {
    let find = |colour: gatefold_panel::Colour| {
        entries
            .iter()
            .position(|e| e.colour == colour)
            .map(|i| pal[i].linear)
    };
    let luminance = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let darkest = pal
        .iter()
        .min_by(|a, b| luminance(&a.linear).total_cmp(&luminance(&b.linear)));
    let lightest = pal
        .iter()
        .max_by(|a, b| luminance(&a.linear).total_cmp(&luminance(&b.linear)));
    let black = find(gatefold_panel::Colour::Black).unwrap_or(darkest.expect("palette").linear);
    let white = find(gatefold_panel::Colour::White).unwrap_or(lightest.expect("palette").linear);
    std::array::from_fn(|c| std::array::from_fn(|v| black[c] + lut[v] * (white[c] - black[c])))
}

struct PalColour {
    code: u8,
    linear: [f32; 3],
    opp: [f32; 3],
}

fn nearest(pal: &[PalColour], opp: [f32; 3]) -> &PalColour {
    let mut best = &pal[0];
    let mut best_d = f32::MAX;
    for p in pal {
        let d = (p.opp[0] - opp[0]).powi(2)
            + CHROMA_WEIGHT * ((p.opp[1] - opp[1]).powi(2) + (p.opp[2] - opp[2]).powi(2));
        if d < best_d {
            best_d = d;
            best = p;
        }
    }
    best
}

fn srgb_to_linear_lut() -> [f32; 256] {
    std::array::from_fn(|i| {
        let c = i as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Linear sRGB to luminance and two opponent axes (red–green and
/// blue–yellow). The space is linear, as the error diffusion is.
fn opponent([r, g, b]: [f32; 3]) -> [f32; 3] {
    [
        0.2126 * r + 0.7152 * g + 0.0722 * b,
        0.5 * (r - g),
        0.5 * (b - 0.5 * (r + g)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gatefold_panel::{Colour, PanelProfile};
    use image::Rgb;

    fn palette() -> Vec<PaletteEntry> {
        PanelProfile::inky_impression_13().palette
    }

    #[test]
    fn palette_colours_map_to_themselves_without_diffusion() {
        let pal = palette();
        for method in [Dither::Nearest] {
            for e in &pal {
                let img = RgbImage::from_pixel(16, 16, Rgb(e.rgb));
                let frame = dither(&img, &pal, method);
                assert!(
                    frame.pixels().iter().all(|&c| c == e.colour.code()),
                    "{:?} with {method:?}",
                    e.colour
                );
            }
        }
    }

    #[test]
    fn image_black_and_white_become_palette_black_and_white() {
        let pal = palette();
        for (rgb, colour) in [([0, 0, 0], Colour::Black), ([255, 255, 255], Colour::White)] {
            let img = RgbImage::from_pixel(32, 32, Rgb(rgb));
            for method in [Dither::FloydSteinberg, Dither::Atkinson] {
                let frame = dither(&img, &pal, method);
                assert!(
                    frame.pixels().iter().all(|&c| c == colour.code()),
                    "{colour:?} {method:?}"
                );
            }
        }
    }

    #[test]
    fn mid_grey_is_black_and_white_with_the_same_brightness() {
        let pal = palette();
        let lut = srgb_to_linear_lut();
        // A grey halfway between black and white in linear light. After tone
        // scaling it is halfway between the palette black and white.
        let target = 0.5;
        let grey = (0..256)
            .min_by(|&a, &b| (lut[a] - target).abs().total_cmp(&(lut[b] - target).abs()))
            .unwrap() as u8;
        let img = RgbImage::from_pixel(64, 64, Rgb([grey; 3]));
        let frame = dither(&img, &pal, Dither::FloydSteinberg);
        let n = frame.pixels().len() as f32;
        let whites = frame
            .pixels()
            .iter()
            .filter(|&&c| c == Colour::White.code())
            .count() as f32;
        let blacks = frame
            .pixels()
            .iter()
            .filter(|&&c| c == Colour::Black.code())
            .count() as f32;
        assert!(
            (whites + blacks) / n > 0.95,
            "grey must use black and white"
        );
        assert!(
            (whites / n - 0.5).abs() < 0.06,
            "white share {}",
            whites / n
        );
    }

    #[test]
    fn the_pimoroni_method_loses_a_light_pink() {
        let pal = palette();
        // The ground of a cover that was a white square on the panel.
        let pink = RgbImage::from_pixel(200, 200, Rgb([223, 142, 218]));
        let share = |frame: &IndexedFrame, ink: Colour| {
            let n = frame.pixels().iter().filter(|&&c| c == ink.code()).count();
            n as f32 / frame.pixels().len() as f32
        };
        assert!(share(&dither(&pink, &pal, Dither::Pimoroni), Colour::White) > 0.9);
        assert!(pimoroni_colour_loss(&pink, &pal) > 0.9);
        // The Gatefold method keeps the colour as red and blue dots.
        let kept = dither(&pink, &pal, Dither::FloydSteinberg);
        assert!(share(&kept, Colour::Red) > 0.1);
        assert!(share(&kept, Colour::Blue) > 0.1);
    }

    #[test]
    fn usual_colours_have_no_colour_loss() {
        let pal = palette();
        for rgb in [
            [0, 0, 0],
            [128, 128, 128],
            [255, 255, 255],
            [200, 30, 30],
            [30, 30, 200],
            [30, 140, 60],
            [230, 200, 40],
            [120, 80, 40],
            [225, 170, 140],
        ] {
            let flat = RgbImage::from_pixel(160, 120, Rgb(rgb));
            assert_eq!(pimoroni_colour_loss(&flat, &pal), 0.0, "{rgb:?}");
        }
        assert_eq!(pimoroni_colour_loss(&RgbImage::new(0, 0), &pal), 0.0);
    }

    #[test]
    fn output_has_only_valid_codes() {
        let pal = palette();
        let img = RgbImage::from_fn(120, 90, |x, y| {
            Rgb([(x * 2) as u8, (y * 3) as u8, ((x + y) % 256) as u8])
        });
        for method in [Dither::FloydSteinberg, Dither::Atkinson] {
            let frame = dither(&img, &pal, method);
            assert_eq!(frame.first_invalid_code(), None);
        }
    }
}

#[cfg(test)]
/// Run with `cargo test -p gatefold-render -- --ignored --nocapture` to see
/// how near the dither comes to real-world colours on the current palette.
mod probe {
    use super::*;
    #[test]
    #[ignore]
    fn report_patch_errors() {
        let pal = gatefold_panel::PanelProfile::inky_impression_13().palette;
        let lut = srgb_to_linear_lut();
        let p: Vec<PalColour> = pal
            .iter()
            .map(|e| {
                let l = e.rgb.map(|c| lut[c as usize]);
                PalColour {
                    code: e.colour.code(),
                    linear: l,
                    opp: opponent(l),
                }
            })
            .collect();
        let tone = tone_luts(&lut, &p, &pal);
        let patches: [(&str, [u8; 3]); 10] = [
            ("grey64", [64; 3]),
            ("grey128", [128; 3]),
            ("grey200", [200; 3]),
            ("dkpurple", [60, 0, 60]),
            ("dkred", [80, 10, 10]),
            ("skin", [224, 172, 140]),
            ("sky", [120, 170, 230]),
            ("navy", [20, 30, 80]),
            ("olive", [110, 110, 40]),
            ("orange", [240, 140, 30]),
        ];
        let mut total = 0.0;
        for (name, rgb) in patches {
            let img = RgbImage::from_pixel(96, 96, image::Rgb(rgb));
            let f = dither(&img, &pal, Dither::FloydSteinberg);
            let mut sum = [0f32; 3];
            let mut counts = [0usize; 7];
            for &c in f.pixels() {
                counts[c as usize] += 1;
                let e = p.iter().find(|q| q.code == c).unwrap();
                for (acc, v) in sum.iter_mut().zip(e.linear) {
                    *acc += v;
                }
            }
            let n = f.pixels().len() as f32;
            let want = [
                tone[0][rgb[0] as usize],
                tone[1][rgb[1] as usize],
                tone[2][rgb[2] as usize],
            ];
            let err: f32 = (0..3)
                .map(|k| (sum[k] / n - want[k]).powi(2))
                .sum::<f32>()
                .sqrt();
            total += err;
            println!("{name:9} err {err:.3} counts {counts:?}");
        }
        println!("TOTAL {total:.3} weight {CHROMA_WEIGHT}");
    }
}

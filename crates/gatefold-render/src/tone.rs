//! Tone changes before the dither.

use image::RgbImage;

/// Make the shadows lighter and keep the colour.
///
/// The curve is `y = l + amount · l · (1 − l)²` on the luma `l` (0 to 1, from
/// the sRGB values). It changes the darkest and the brightest tones the
/// least, and the low middle tones the most. Each pixel's three channels get
/// the same scale, so the ratio between them (the hue and the saturation)
/// does not change. `amount` 0 changes nothing. 0.6 makes luma 0.2 into 0.28.
pub fn lift_shadows(image: &mut RgbImage, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let lut: Vec<f32> = (0..=255u32)
        .map(|i| {
            let l = i as f32 / 255.0;
            if l == 0.0 {
                1.0
            } else {
                let y = l + amount * l * (1.0 - l) * (1.0 - l);
                y / l
            }
        })
        .collect();
    for p in image.pixels_mut() {
        let [r, g, b] = p.0;
        let luma = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round() as usize;
        let scale = lut[luma.min(255)];
        p.0 = [r, g, b].map(|c| (c as f32 * scale).round().min(255.0) as u8);
    }
}

/// Colourfulness (Hasler and Süsstrunk, 2003) of the sRGB values. About 0
/// for a grey image, 15 to 33 for a muted photo, 45 or more for a colourful
/// one. Reads at most about 40 000 pixels.
pub fn colourfulness(image: &RgbImage) -> f32 {
    let (w, h) = image.dimensions();
    let step = ((w as u64 * h as u64 / 40_000) as f64).sqrt().max(1.0) as u32;
    let (mut n, mut s_rg, mut s_yb, mut q_rg, mut q_yb) = (0f64, 0f64, 0f64, 0f64, 0f64);
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let [r, g, b] = image.get_pixel(x, y).0.map(f64::from);
            let rg = r - g;
            let yb = 0.5 * (r + g) - b;
            n += 1.0;
            s_rg += rg;
            s_yb += yb;
            q_rg += rg * rg;
            q_yb += yb * yb;
        }
    }
    if n == 0.0 {
        return 0.0;
    }
    let (m_rg, m_yb) = (s_rg / n, s_yb / n);
    let var_rg = (q_rg / n - m_rg * m_rg).max(0.0);
    let var_yb = (q_yb / n - m_yb * m_yb).max(0.0);
    ((var_rg + var_yb).sqrt() + 0.3 * (m_rg * m_rg + m_yb * m_yb).sqrt()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifts_shadows_and_keeps_black_and_white() {
        let mut img = RgbImage::from_fn(4, 1, |x, _| {
            image::Rgb(match x {
                0 => [0, 0, 0],
                1 => [255, 255, 255],
                2 => [51, 51, 51],
                _ => [60, 30, 20],
            })
        });
        lift_shadows(&mut img, 0.6);
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0]);
        assert_eq!(img.get_pixel(1, 0).0, [255, 255, 255]);
        assert_eq!(img.get_pixel(2, 0).0, [71, 71, 71]);
        let [r, g, b] = img.get_pixel(3, 0).0;
        assert!(r > 60 && g > 30 && b > 20);
        assert!((r as f32 / g as f32 - 2.0).abs() < 0.1, "the hue stays");
    }

    #[test]
    fn grey_has_no_colourfulness() {
        let grey = RgbImage::from_fn(50, 50, |x, _| image::Rgb([(x * 5) as u8; 3]));
        assert!(colourfulness(&grey) < 0.01);
        let bands = RgbImage::from_fn(60, 10, |x, _| {
            image::Rgb(if x < 30 { [220, 30, 30] } else { [30, 60, 220] })
        });
        assert!(colourfulness(&bands) > 45.0);
    }
}

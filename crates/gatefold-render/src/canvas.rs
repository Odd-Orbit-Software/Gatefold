//! A drawing surface in panel colours, in view coordinates.
//!
//! The layouts draw solid shapes and text directly in palette colours. Only
//! images (a cover, a blur) go through the ditherer, and only inside their
//! own rectangle. Text never touches the ditherer, so its edges stay clean.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::RgbImage;

use crate::{Dither, Orientation, dither};

/// A rectangle in view pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }

    /// The same rectangle, moved by `dx`, `dy`.
    pub fn offset(&self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// The same centre, `by` pixels larger on each side.
    pub fn grow(&self, by: i32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            (self.w as i32 + 2 * by).max(0) as u32,
            (self.h as i32 + 2 * by).max(0) as u32,
        )
    }
}

pub struct Canvas {
    width: u32,
    height: u32,
    codes: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, ground: Colour) -> Self {
        Self {
            width,
            height,
            codes: vec![ground.code(); (width * height) as usize],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        (x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height)
            .then(|| self.codes[(y as u32 * self.width + x as u32) as usize])
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: Colour) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            self.codes[(y as u32 * self.width + x as u32) as usize] = c.code();
        }
    }

    pub fn fill(&mut self, r: Rect, c: Colour) {
        // A rect outside the canvas draws nothing.
        let x0 = r.x.clamp(0, self.width as i32);
        let y0 = r.y.clamp(0, self.height as i32);
        let x1 = r.right().min(self.width as i32);
        let y1 = r.bottom().min(self.height as i32);
        for y in y0..y1 {
            let row = (y as u32 * self.width) as usize;
            self.codes[row + x0 as usize..row + x1.max(x0) as usize].fill(c.code());
        }
    }

    /// A frame line of `t` pixels inside the edge of `r`.
    pub fn outline(&mut self, r: Rect, t: u32, c: Colour) {
        let t = t.min(r.w / 2).min(r.h / 2);
        self.fill(Rect::new(r.x, r.y, r.w, t), c);
        self.fill(Rect::new(r.x, r.bottom() - t as i32, r.w, t), c);
        self.fill(Rect::new(r.x, r.y, t, r.h), c);
        self.fill(Rect::new(r.right() - t as i32, r.y, t, r.h), c);
    }

    /// A ring from radius `inner` to radius `outer` (a disc when `inner` is
    /// 0). Pixel centres decide, so the edge has no grey.
    pub fn ring(&mut self, cx: f32, cy: f32, inner: f32, outer: f32, c: Colour) {
        let y0 = ((cy - outer).floor() as i32).max(0);
        let y1 = ((cy + outer).ceil() as i32).min(self.height as i32 - 1);
        let (i2, o2) = (inner * inner, outer * outer);
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            let half = (o2 - dy * dy).max(0.0).sqrt();
            let x0 = ((cx - half).floor() as i32).max(0);
            let x1 = ((cx + half).ceil() as i32).min(self.width as i32 - 1);
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let d2 = dx * dx + dy * dy;
                if d2 <= o2 && d2 >= i2 {
                    self.set(x, y, c);
                }
            }
        }
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Colour) {
        self.ring(cx, cy, 0.0, r, c);
    }

    /// Dither `img` with the panel palette and put it at `at`. The image must
    /// already have the size of `at`. Pixels that `mask` rejects keep their
    /// colour.
    pub fn image(
        &mut self,
        img: &RgbImage,
        x: i32,
        y: i32,
        profile: &PanelProfile,
        method: Dither,
        mask: Option<&dyn Fn(i32, i32) -> bool>,
    ) {
        let frame = dither(img, &profile.palette, method);
        let w = frame.width() as i32;
        for (i, &code) in frame.pixels().iter().enumerate() {
            let px = x + i as i32 % w;
            let py = y + i as i32 / w;
            if mask.is_none_or(|m| m(px, py))
                && px >= 0
                && py >= 0
                && (px as u32) < self.width
                && (py as u32) < self.height
            {
                self.codes[(py as u32 * self.width + px as u32) as usize] = code;
            }
        }
    }

    /// Turn the canvas into a frame in panel coordinates.
    pub fn into_frame(self, orientation: Orientation) -> IndexedFrame {
        match orientation {
            Orientation::Landscape => {
                IndexedFrame::from_codes(self.width, self.height, self.codes).expect("size")
            }
            Orientation::Portrait => {
                // Same turn as `Orientation::to_panel`: a quarter turn
                // anticlockwise. View (x, y) goes to panel (y, W - 1 - x).
                let (vw, vh) = (self.width, self.height);
                let (pw, ph) = (vh, vw);
                let mut out = vec![0u8; self.codes.len()];
                for vy in 0..vh {
                    for vx in 0..vw {
                        let px = vy;
                        let py = vw - 1 - vx;
                        out[(py * pw + px) as usize] = self.codes[(vy * vw + vx) as usize];
                    }
                }
                IndexedFrame::from_codes(pw, ph, out).expect("size")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_turn_matches_the_photo_turn() {
        // A 3 × 2 view with one marked pixel at view (2, 0), the top right.
        let mut c = Canvas::new(3, 2, Colour::White);
        c.set(2, 0, Colour::Red);
        let frame = c.into_frame(Orientation::Portrait);
        let mut img = RgbImage::new(3, 2);
        img.put_pixel(2, 0, image::Rgb([255, 0, 0]));
        let turned = Orientation::Portrait.to_panel(img);
        assert_eq!((frame.width(), frame.height()), turned.dimensions());
        for (i, p) in turned.pixels().enumerate() {
            let red = p.0[0] == 255;
            assert_eq!(frame.pixels()[i] == Colour::Red.code(), red, "pixel {i}");
        }
    }
}

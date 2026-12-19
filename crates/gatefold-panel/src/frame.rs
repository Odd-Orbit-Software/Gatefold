//! Frames of native colour codes.

use crate::Colour;

/// A frame with one byte for each pixel. Each byte is a native colour code
/// (see [`Colour`]). Row-major, `width` pixels per row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedFrame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl IndexedFrame {
    /// A frame filled with one colour.
    pub fn filled(width: u32, height: u32, colour: Colour) -> Self {
        Self {
            width,
            height,
            pixels: vec![colour.code(); (width * height) as usize],
        }
    }

    /// A frame from raw codes. Returns `None` if the length is wrong.
    pub fn from_codes(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == (width * height) as usize).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn get(&self, x: u32, y: u32) -> u8 {
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: u32, y: u32, colour: Colour) {
        self.pixels[(y * self.width + x) as usize] = colour.code();
    }

    /// Fill a rectangle. Parts outside the frame are ignored.
    pub fn fill_rect(&mut self, x: u32, y: u32, w: u32, h: u32, colour: Colour) {
        let x1 = (x + w).min(self.width);
        let y1 = (y + h).min(self.height);
        for yy in y.min(self.height)..y1 {
            let row = (yy * self.width) as usize;
            self.pixels[row + x as usize..row + x1 as usize].fill(colour.code());
        }
    }

    /// The first code that is not a valid [`Colour`], if any.
    pub fn first_invalid_code(&self) -> Option<u8> {
        self.pixels
            .iter()
            .copied()
            .find(|&c| Colour::from_code(c).is_none())
    }

    /// Turn the frame 90° clockwise. A 1200×1600 portrait frame becomes a
    /// 1600×1200 frame for a panel that hangs in portrait with its top edge
    /// on the right.
    pub fn rotated_clockwise(&self) -> Self {
        let (w, h) = (self.width, self.height);
        let mut out = vec![0u8; self.pixels.len()];
        for y in 0..h {
            for x in 0..w {
                // (x, y) moves to (h - 1 - y, x) in a frame of width h.
                out[(x * h + (h - 1 - y)) as usize] = self.pixels[(y * w + x) as usize];
            }
        }
        Self {
            width: h,
            height: w,
            pixels: out,
        }
    }

    /// The reference test frame. It is not symmetric, so a wrong rotation or
    /// split changes its hash. Pimoroni driver captures use the same pattern:
    /// `codes[(x/7 + y/13 + x*y/977) % 6]`, `codes = [0, 1, 2, 3, 5, 6]`.
    pub fn reference_pattern(width: u32, height: u32) -> Self {
        let codes = Colour::ALL.map(Colour::code);
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height as u64 {
            for x in 0..width as u64 {
                pixels.push(codes[((x / 7 + y / 13 + x * y / 977) % 6) as usize]);
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Six vertical bands, one for each colour, in [`Colour::ALL`] order.
    pub fn colour_bands(width: u32, height: u32) -> Self {
        let mut frame = Self::filled(width, height, Colour::White);
        let band = width.div_ceil(6);
        for (i, colour) in Colour::ALL.into_iter().enumerate() {
            frame.fill_rect(i as u32 * band, 0, band, height, colour);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_moves_corners_clockwise() {
        let mut f = IndexedFrame::filled(3, 2, Colour::White);
        f.set(0, 0, Colour::Red); // top-left
        f.set(2, 1, Colour::Blue); // bottom-right
        let r = f.rotated_clockwise();
        assert_eq!((r.width(), r.height()), (2, 3));
        assert_eq!(r.get(1, 0), Colour::Red.code()); // top-left -> top-right
        assert_eq!(r.get(0, 2), Colour::Blue.code()); // bottom-right -> bottom-left
    }

    #[test]
    fn four_rotations_are_identity() {
        let f = IndexedFrame::reference_pattern(40, 30);
        let r = f
            .rotated_clockwise()
            .rotated_clockwise()
            .rotated_clockwise()
            .rotated_clockwise();
        assert_eq!(f, r);
    }

    #[test]
    fn bands_cover_all_colours() {
        let f = IndexedFrame::colour_bands(1600, 1200);
        assert_eq!(f.first_invalid_code(), None);
        for (i, c) in Colour::ALL.into_iter().enumerate() {
            assert_eq!(f.get(i as u32 * 267 + 10, 600), c.code());
        }
    }
}

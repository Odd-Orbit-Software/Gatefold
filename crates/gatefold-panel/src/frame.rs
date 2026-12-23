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

    /// The first code that is not one of `colours`, if any. A driver uses
    /// this to refuse an ink that its panel does not have.
    pub fn first_code_outside(&self, colours: &[Colour]) -> Option<u8> {
        let mut ok = [false; 256];
        for c in colours {
            ok[c.code() as usize] = true;
        }
        self.pixels.iter().copied().find(|&c| !ok[c as usize])
    }

    /// The reference test frame. It is not symmetric, so a wrong rotation or
    /// split changes its hash. Pimoroni driver captures use the same pattern:
    /// `codes[(x/7 + y/13 + x*y/977) % n]`, where `codes` are the `n` native
    /// codes of the panel in ascending order. Give `colours` in that order:
    /// [`Colour::SPECTRA6`] or [`Colour::ACEP7`].
    pub fn reference_pattern(width: u32, height: u32, colours: &[Colour]) -> Self {
        let n = colours.len() as u64;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height as u64 {
            for x in 0..width as u64 {
                pixels.push(colours[((x / 7 + y / 13 + x * y / 977) % n) as usize].code());
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Vertical bands, one for each of `colours`, from left to right. A white
    /// square marks the top-left corner and a red square the bottom-right
    /// corner, so a wrong orientation shows.
    pub fn colour_bands(width: u32, height: u32, colours: &[Colour]) -> Self {
        let mut frame = Self::filled(width, height, Colour::White);
        let band = width.div_ceil(colours.len() as u32);
        for (i, colour) in colours.iter().enumerate() {
            frame.fill_rect(i as u32 * band, 0, band, height, *colour);
        }
        let mark = (width.min(height) / 8).max(1);
        frame.fill_rect(0, 0, mark, mark, Colour::White);
        frame.fill_rect(width - mark, height - mark, mark, mark, Colour::Red);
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
        let f = IndexedFrame::reference_pattern(40, 30, &Colour::SPECTRA6);
        let r = f
            .rotated_clockwise()
            .rotated_clockwise()
            .rotated_clockwise()
            .rotated_clockwise();
        assert_eq!(f, r);
    }

    #[test]
    fn bands_cover_all_colours() {
        for colours in [&Colour::SPECTRA6[..], &Colour::ACEP7[..]] {
            let f = IndexedFrame::colour_bands(1600, 1200, colours);
            assert_eq!(f.first_code_outside(colours), None);
            let band = 1600u32.div_ceil(colours.len() as u32);
            for (i, c) in colours.iter().enumerate() {
                assert_eq!(f.get(i as u32 * band + 10, 600), c.code());
            }
            // The corner marks.
            assert_eq!(f.get(5, 5), Colour::White.code());
            assert_eq!(f.get(1595, 1195), Colour::Red.code());
        }
    }

    #[test]
    fn finds_an_ink_that_the_panel_does_not_have() {
        let mut f = IndexedFrame::filled(4, 4, Colour::White);
        assert_eq!(f.first_code_outside(&Colour::SPECTRA6), None);
        f.set(2, 2, Colour::Orange);
        assert_eq!(f.first_code_outside(&Colour::SPECTRA6), Some(4));
        assert_eq!(f.first_code_outside(&Colour::ACEP7), None);
    }
}

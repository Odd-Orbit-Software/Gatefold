//! Driver for the EL133UF1 controller pair of the Inky Impression 13.3"
//! (E Ink Spectra 6, 1600 × 1200).
//!
//! The command sequence is adapted from Pimoroni's `inky` library,
//! `inky/inky_el133uf1.py` (MIT License, Copyright (c) 2018 Pimoroni Ltd.).
//! The test `tests/pimoroni_transcript.rs` checks that this driver sends the
//! same pin changes and bytes as that library (version 2.8.0).
//!
//! The panel has two controllers. Each controller drives one half of the
//! panel. GPIO chip selects pick the controller: CS0 for the first 600
//! columns of the rotated frame, CS1 for the rest.

use std::time::{Duration, Instant};

use crate::hal::{Hal, Line};
use crate::{Colour, IndexedFrame, Panel, PanelError, PanelProfile, RefreshSpeed, RefreshStats};

mod cmd {
    pub const PSR: u8 = 0x00;
    pub const PWR: u8 = 0x01;
    pub const POF: u8 = 0x02;
    pub const POFS: u8 = 0x03;
    pub const PON: u8 = 0x04;
    pub const BTST_N: u8 = 0x05;
    pub const BTST_P: u8 = 0x06;
    pub const DTM: u8 = 0x10;
    pub const DRF: u8 = 0x12;
    pub const PLL: u8 = 0x30;
    pub const CDI: u8 = 0x50;
    pub const TCON: u8 = 0x60;
    pub const TRES: u8 = 0x61;
    pub const ANTM: u8 = 0x74;
    pub const AGID: u8 = 0x86;
    pub const CMDA4: u8 = 0xA4;
    pub const DCDC: u8 = 0xA5;
    pub const BUCK_BOOST_VDDN: u8 = 0xB0;
    pub const TFT_VCOM_POWER: u8 = 0xB1;
    pub const EN_BUF: u8 = 0xB6;
    pub const BOOST_VDDP_EN: u8 = 0xB7;
    pub const CCSET: u8 = 0xE0;
    pub const PWS: u8 = 0xE3;
    pub const CMD66: u8 = 0xF0;
}

/// Which controllers receive a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cs {
    Zero,
    One,
    Both,
}

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 1200;
/// Columns of the rotated frame for each controller.
const HALF: u32 = 600;
/// Largest single SPI write. The kernel spidev buffer is 4096 bytes by default.
const SPI_CHUNK: usize = 4096;

pub struct El133uf1<H: Hal> {
    hal: H,
    profile: PanelProfile,
    border: Colour,
}

impl<H: Hal> El133uf1<H> {
    pub fn new(hal: H) -> Self {
        Self {
            hal,
            profile: PanelProfile::inky_impression_13(),
            border: Colour::White,
        }
    }

    pub fn into_hal(self) -> H {
        self.hal
    }

    fn command(&mut self, cs: Cs, command: u8, data: Option<&[u8]>) -> Result<(), PanelError> {
        if matches!(cs, Cs::Zero | Cs::Both) {
            self.hal.set(Line::Cs0, false)?;
        }
        if matches!(cs, Cs::One | Cs::Both) {
            self.hal.set(Line::Cs1, false)?;
        }
        self.hal.set(Line::Dc, false)?;
        self.hal.spi_write(&[command])?;
        if let Some(data) = data {
            self.hal.set(Line::Dc, true)?;
            for chunk in data.chunks(SPI_CHUNK) {
                self.hal.spi_write(chunk)?;
            }
        }
        self.hal.set(Line::Cs0, true)?;
        self.hal.set(Line::Cs1, true)?;
        self.hal.set(Line::Dc, false)?;
        Ok(())
    }

    /// Wait while the panel is busy. A timeout is not fatal (as in Pimoroni's
    /// driver). It is reported in `warnings`.
    fn busy_wait(
        &mut self,
        timeout: Duration,
        warnings: &mut Vec<String>,
    ) -> Result<(), PanelError> {
        let start = Instant::now();
        while self.hal.busy()? {
            if start.elapsed() > timeout {
                warnings.push(format!(
                    "busy wait timed out after {:.2} s",
                    timeout.as_secs_f32()
                ));
                return Ok(());
            }
            self.hal.sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// After DRF: wait for the panel to go busy, then wait for it to clear.
    /// Sending POF during a refresh can latch the panel into a fault, so this
    /// never returns early unless the timeout expires.
    fn refresh_wait(
        &mut self,
        timeout: Duration,
        warnings: &mut Vec<String>,
    ) -> Result<(), PanelError> {
        let start = Instant::now();
        while !self.hal.busy()? {
            if start.elapsed() > timeout {
                warnings.push(format!(
                    "panel did not go busy within {:.0} s",
                    timeout.as_secs_f32()
                ));
                return Ok(());
            }
            self.hal.sleep(Duration::from_millis(10));
        }
        while self.hal.busy()? {
            if start.elapsed() > timeout {
                warnings.push(format!(
                    "refresh timed out after {:.0} s",
                    timeout.as_secs_f32()
                ));
                return Ok(());
            }
            self.hal.sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn setup(&mut self, speed: RefreshSpeed, warnings: &mut Vec<String>) -> Result<(), PanelError> {
        use cmd::*;

        self.hal.set(Line::Reset, false)?;
        self.hal.sleep(Duration::from_millis(30));
        self.hal.set(Line::Reset, true)?;
        self.hal.sleep(Duration::from_millis(300));
        self.busy_wait(Duration::from_secs(1), warnings)?;

        let cdi = (self.border.code() << 5) | 0x17;
        let init: [(Cs, u8, &[u8]); 21] = [
            (
                Cs::Zero,
                ANTM,
                &[0x00, 0x0C, 0x0C, 0xD9, 0xDD, 0xDD, 0x15, 0x15, 0x55],
            ),
            (Cs::Both, CMD66, &[0x49, 0x55, 0x13, 0x5D, 0x05, 0x10]),
            (Cs::Both, PSR, &[0xDF, 0x6B]),
            (Cs::Zero, DCDC, &[0x44, 0x54, 0x00]),
            (Cs::Both, PLL, &[speed.pll()]),
            (Cs::Both, CDI, &[cdi]),
            (Cs::Both, TCON, &[0x03, 0x03]),
            (Cs::Zero, POFS, &[0x00, 0xC0, 0x03, 0xA8]),
            (Cs::One, POFS, &[0x00, 0xC0, 0x03, 0x9A]),
            (Cs::Both, AGID, &[0x10]),
            (Cs::Both, PWS, &[0x22]),
            (Cs::Both, CCSET, &[0x01]),
            // 1200 × 800 for each controller, big-endian.
            (Cs::Both, TRES, &[0x04, 0xB0, 0x03, 0x20]),
            (
                Cs::Zero,
                CMDA4,
                &[0x03, 0x00, 0x01, 0x03, 0x00, 0x03, 0x00, 0x00, 0x00],
            ),
            (Cs::Zero, PWR, &[0x0F, 0x00, 0x28, 0x2C, 0x28, 0x38]),
            (Cs::Zero, EN_BUF, &[0x07]),
            (Cs::Zero, BTST_P, &[0xE0, 0x20]),
            (Cs::Zero, BOOST_VDDP_EN, &[0x01]),
            (Cs::Zero, BTST_N, &[0xE0, 0x20]),
            (Cs::Zero, BUCK_BOOST_VDDN, &[0x01]),
            (Cs::Zero, TFT_VCOM_POWER, &[0x02]),
        ];
        for (cs, command, data) in init {
            self.command(cs, command, Some(data))?;
        }
        Ok(())
    }
}

/// Rotate the 1600 × 1200 frame 90° clockwise to the panel's own orientation
/// (1200 columns × 1600 rows), split it into two 600-column halves and pack
/// each half at 4 bits per pixel, high nibble first.
pub fn pack(frame: &IndexedFrame) -> [Vec<u8>; 2] {
    let half_len = (WIDTH * HALF / 2) as usize;
    let mut halves = [Vec::with_capacity(half_len), Vec::with_capacity(half_len)];
    let px = frame.pixels();
    for (h, out) in halves.iter_mut().enumerate() {
        let cols = h as u32 * HALF..(h as u32 + 1) * HALF;
        for row in 0..WIDTH {
            // Rotated pixel (row, col) comes from frame (x = row, y = HEIGHT - 1 - col).
            let mut col = cols.start;
            while col < cols.end {
                let a = px[((HEIGHT - 1 - col) * WIDTH + row) as usize];
                let b = px[((HEIGHT - 2 - col) * WIDTH + row) as usize];
                out.push(((a << 4) & 0xF0) | (b & 0x0F));
                col += 2;
            }
        }
    }
    halves
}

impl<H: Hal + Send> Panel for El133uf1<H> {
    fn profile(&self) -> &PanelProfile {
        &self.profile
    }

    fn show(
        &mut self,
        frame: &IndexedFrame,
        speed: RefreshSpeed,
    ) -> Result<RefreshStats, PanelError> {
        if (frame.width(), frame.height()) != (WIDTH, HEIGHT) {
            return Err(PanelError::FrameSize {
                got_w: frame.width(),
                got_h: frame.height(),
                want_w: WIDTH,
                want_h: HEIGHT,
            });
        }
        // The Gatefold codes of the Spectra 6 inks are the native codes.
        if let Some(code) = frame.first_code_outside(&Colour::SPECTRA6) {
            return Err(PanelError::BadColour(code));
        }
        let [a, b] = pack(frame);
        let mut stats = RefreshStats::default();
        let start = Instant::now();

        self.setup(speed, &mut stats.warnings)?;
        stats.setup = start.elapsed();

        let t = Instant::now();
        self.command(Cs::Zero, cmd::DTM, Some(&a))?;
        self.command(Cs::One, cmd::DTM, Some(&b))?;
        stats.transfer = t.elapsed();

        self.command(Cs::Both, cmd::PON, None)?;
        self.busy_wait(Duration::from_secs(1), &mut stats.warnings)?;

        let t = Instant::now();
        self.command(Cs::Both, cmd::DRF, Some(&[0x00]))?;
        self.refresh_wait(Duration::from_secs(65), &mut stats.warnings)?;
        stats.refresh = t.elapsed();

        self.command(Cs::Both, cmd::POF, Some(&[0x00]))?;
        self.busy_wait(Duration::from_secs(1), &mut stats.warnings)?;

        stats.total = start.elapsed();
        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_rotates_and_splits() {
        let mut f = IndexedFrame::filled(WIDTH, HEIGHT, Colour::White);
        // Bottom-left pixel of the frame is the first pixel sent to CS0.
        f.set(0, HEIGHT - 1, Colour::Red);
        // Top-left pixel of the frame is the last pixel of the first row on CS1.
        f.set(0, 0, Colour::Blue);
        let [a, b] = pack(&f);
        assert_eq!(a.len(), 480_000);
        assert_eq!(b.len(), 480_000);
        assert_eq!(a[0], 0x31);
        assert_eq!(b[299], 0x15);
        assert_eq!(a[1], 0x11);
    }
}

//! Driver for the E640 and E673 controllers of the small Spectra 6 panels:
//! the Inky Impression 4.0" (600 × 400) and 7.3" (800 × 480).
//!
//! The command sequences are adapted from Pimoroni's `inky` library,
//! `inky/inky_e640.py` and `inky/inky_e673.py` (MIT License, Copyright (c)
//! 2018 Pimoroni Ltd.). The test `tests/pimoroni_transcript.rs` checks that
//! this driver sends the same pin changes and bytes as that library
//! (version 2.8.0), for each speed.
//!
//! **Not tested on a panel.** The project does not have these panels. The
//! busy waits are in [`crate::busy`].
//!
//! The two controllers use the same commands. The differences:
//!
//! - The 4.0" panel is a portrait panel of 400 × 600. The driver turns the
//!   frame, as Pimoroni's `rot90(buf, -1)` does.
//! - The last byte of BTST2 before the refresh is 0x47 (E640) or 0x49
//!   (E673).
//! - The E673 gets a PSR command after POF.

use std::time::{Duration, Instant};

use crate::busy;
use crate::hal::{Hal, Line};
use crate::profile::DriverKind;
use crate::{Colour, IndexedFrame, Panel, PanelError, PanelProfile, RefreshSpeed, RefreshStats};

mod cmd {
    pub const PSR: u8 = 0x00;
    pub const PWR: u8 = 0x01;
    pub const POF: u8 = 0x02;
    pub const POFS: u8 = 0x03;
    pub const PON: u8 = 0x04;
    pub const BTST1: u8 = 0x05;
    pub const BTST2: u8 = 0x06;
    pub const BTST3: u8 = 0x08;
    pub const DTM1: u8 = 0x10;
    pub const DRF: u8 = 0x12;
    pub const PLL: u8 = 0x30;
    pub const CDI: u8 = 0x50;
    pub const TCON: u8 = 0x60;
    pub const TRES: u8 = 0x61;
    pub const VDCS: u8 = 0x82;
    pub const CMDH: u8 = 0xAA;
    pub const PWS: u8 = 0xE3;
}

/// Largest single SPI write. The kernel spidev buffer is 4096 bytes by default.
const SPI_CHUNK: usize = 4096;
/// The fixed waits of Pimoroni's drivers.
const SHORT: Duration = Duration::from_millis(300);
const REFRESH: Duration = Duration::from_secs(40);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Model {
    /// 4.0": 600 × 400 for Gatefold, 400 × 600 for the controller.
    E640,
    /// 7.3": 800 × 480.
    E673,
}

pub struct E6xx<H: Hal> {
    hal: H,
    profile: PanelProfile,
    model: Model,
    border: Colour,
}

impl<H: Hal> E6xx<H> {
    /// `profile` must be the E640 profile (600 × 400) or the E673 profile
    /// (800 × 480).
    pub fn new(hal: H, profile: PanelProfile) -> Result<Self, PanelError> {
        let model = match (profile.driver, profile.width, profile.height) {
            (DriverKind::E640, 600, 400) => Model::E640,
            (DriverKind::E673, 800, 480) => Model::E673,
            _ => {
                return Err(PanelError::Unsupported(format!(
                    "the E640 and E673 driver cannot drive {} ({} × {})",
                    profile.name, profile.width, profile.height
                )));
            }
        };
        Ok(Self {
            hal,
            profile,
            model,
            border: Colour::White,
        })
    }

    pub fn into_hal(self) -> H {
        self.hal
    }

    /// The command and its data in one chip-select pulse, as Pimoroni's
    /// `_send_command` does it.
    fn command(&mut self, command: u8, data: Option<&[u8]>) -> Result<(), PanelError> {
        self.hal.set(Line::Cs0, false)?;
        self.hal.set(Line::Dc, false)?;
        self.hal.spi_write(&[command])?;
        if let Some(data) = data {
            self.hal.set(Line::Dc, true)?;
            for chunk in data.chunks(SPI_CHUNK) {
                self.hal.spi_write(chunk)?;
            }
        }
        self.hal.set(Line::Cs0, true)?;
        self.hal.set(Line::Dc, false)
    }

    fn setup(&mut self, speed: RefreshSpeed, warnings: &mut Vec<String>) -> Result<(), PanelError> {
        use cmd::*;

        self.hal.set(Line::Reset, false)?;
        self.hal.sleep(Duration::from_millis(30));
        self.hal.set(Line::Reset, true)?;
        self.hal.sleep(Duration::from_millis(30));
        busy::settle(&mut self.hal, SHORT, "the reset", warnings)?;

        let border = self
            .profile
            .native_codes()
            .get(self.border.code() as usize)
            .copied()
            .flatten()
            .unwrap_or(1);
        let cdi = [(border << 5) | 0x1F];
        // The size for the controller: columns, then rows.
        let tres: [u8; 4] = match self.model {
            Model::E640 => [0x01, 0x90, 0x02, 0x58],
            Model::E673 => [0x03, 0x20, 0x01, 0xE0],
        };
        let pll = [speed.pll()];
        let init: [(u8, &[u8]); 13] = [
            (CMDH, &[0x49, 0x55, 0x20, 0x08, 0x09, 0x18]),
            (PWR, &[0x3F]),
            (PSR, &[0x5F, 0x69]),
            (BTST1, &[0x40, 0x1F, 0x1F, 0x2C]),
            (BTST3, &[0x6F, 0x1F, 0x1F, 0x22]),
            (BTST2, &[0x6F, 0x1F, 0x17, 0x17]),
            (POFS, &[0x00, 0x54, 0x00, 0x44]),
            (TCON, &[0x02, 0x00]),
            (PLL, &pll),
            (CDI, &cdi),
            (TRES, &tres),
            (PWS, &[0x2F]),
            (VDCS, &[0x01]),
        ];
        for (command, data) in init {
            self.command(command, Some(data))?;
        }
        Ok(())
    }
}

/// Pack the frame at 4 bits per pixel, the first pixel of each pair in the
/// high nibble. With `turn`, the rows for the controller are the columns of
/// the frame from left to right, and each row goes from the bottom of the
/// frame to the top: Pimoroni's `rot90(buf, -1)`.
pub fn pack(
    frame: &IndexedFrame,
    profile: &PanelProfile,
    turn: bool,
) -> Result<Vec<u8>, PanelError> {
    if !turn {
        return crate::uc8159::pack(frame, profile);
    }
    let lut = profile.native_codes();
    let native = |code: u8| {
        lut.get(code as usize)
            .copied()
            .flatten()
            .ok_or(PanelError::BadColour(code))
    };
    let (w, h) = (frame.width(), frame.height());
    let mut out = Vec::with_capacity((w * h).div_ceil(2) as usize);
    let mut high: Option<u8> = None;
    for x in 0..w {
        for y in (0..h).rev() {
            let code = native(frame.get(x, y))?;
            match high.take() {
                None => high = Some(code),
                Some(hi) => out.push((hi << 4) | code),
            }
        }
    }
    if let Some(hi) = high {
        out.push(hi << 4);
    }
    Ok(out)
}

impl<H: Hal + Send> Panel for E6xx<H> {
    fn profile(&self) -> &PanelProfile {
        &self.profile
    }

    fn show(
        &mut self,
        frame: &IndexedFrame,
        speed: RefreshSpeed,
    ) -> Result<RefreshStats, PanelError> {
        let (w, h) = (self.profile.width, self.profile.height);
        if (frame.width(), frame.height()) != (w, h) {
            return Err(PanelError::FrameSize {
                got_w: frame.width(),
                got_h: frame.height(),
                want_w: w,
                want_h: h,
            });
        }
        let data = pack(frame, &self.profile, self.model == Model::E640)?;
        let mut stats = RefreshStats::default();
        let start = Instant::now();

        self.setup(speed, &mut stats.warnings)?;
        stats.setup = start.elapsed();

        let t = Instant::now();
        self.command(cmd::DTM1, Some(&data))?;
        stats.transfer = t.elapsed();

        self.command(cmd::PON, None)?;
        busy::settle(&mut self.hal, SHORT, "PON", &mut stats.warnings)?;

        let last = match self.model {
            Model::E640 => 0x47,
            Model::E673 => 0x49,
        };
        self.command(cmd::BTST2, Some(&[0x6F, 0x1F, 0x17, last]))?;
        let t = Instant::now();
        self.command(cmd::DRF, Some(&[0x00]))?;
        busy::refresh(&mut self.hal, REFRESH, &mut stats.warnings)?;
        stats.refresh = t.elapsed();

        self.command(cmd::POF, Some(&[0x00]))?;
        busy::settle(&mut self.hal, SHORT, "POF", &mut stats.warnings)?;
        if self.model == Model::E673 {
            self.command(cmd::PSR, Some(&[0x4F, 0x6E]))?;
            busy::settle(&mut self.hal, SHORT, "PSR", &mut stats.warnings)?;
        }

        stats.total = start.elapsed();
        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel that does not use the busy line: the line stays high.
    #[derive(Default)]
    struct Silent {
        slept: Duration,
        cs1: bool,
    }
    impl Hal for Silent {
        fn set(&mut self, line: Line, _: bool) -> Result<(), PanelError> {
            self.cs1 |= line == Line::Cs1;
            Ok(())
        }
        fn busy(&mut self) -> Result<bool, PanelError> {
            Ok(false)
        }
        fn spi_write(&mut self, _: &[u8]) -> Result<(), PanelError> {
            Ok(())
        }
        fn sleep(&mut self, d: Duration) {
            self.slept += d;
        }
    }

    #[test]
    fn the_4_inch_panel_gets_a_turned_frame() {
        let profile = PanelProfile::inky_impression_4_spectra();
        let mut f = IndexedFrame::filled(600, 400, Colour::White);
        // The bottom-left pixel of the frame is the first pixel for the
        // controller. The top-left pixel is the last pixel of its first row.
        f.set(0, 399, Colour::Red);
        f.set(0, 0, Colour::Blue);
        // The bottom-right pixel is the first pixel of the last row.
        f.set(599, 399, Colour::Green);
        let data = pack(&f, &profile, true).unwrap();
        assert_eq!(data.len(), 120_000);
        assert_eq!(data[0], 0x31);
        assert_eq!(data[199], 0x15);
        assert_eq!(data[599 * 200], 0x61);
        // With no turn, the rows of the frame are the rows for the controller.
        let flat = pack(&f, &profile, false).unwrap();
        assert_eq!(flat[0], 0x51);
        assert_eq!(flat[399 * 300], 0x31);
        // An ink that the panel does not have.
        f.set(5, 5, Colour::Orange);
        assert!(matches!(
            pack(&f, &profile, true),
            Err(PanelError::BadColour(4))
        ));
    }

    #[test]
    fn refuses_a_wrong_size_and_a_wrong_profile() {
        assert!(E6xx::new(Silent::default(), PanelProfile::inky_impression_13()).is_err());
        assert!(E6xx::new(Silent::default(), PanelProfile::inky_impression_73()).is_err());
        let mut p = E6xx::new(
            Silent::default(),
            PanelProfile::inky_impression_73_spectra(),
        )
        .unwrap();
        let f = IndexedFrame::filled(600, 400, Colour::White);
        assert!(matches!(
            p.show(&f, RefreshSpeed::Normal),
            Err(PanelError::FrameSize { .. })
        ));
    }

    #[test]
    fn with_no_busy_signal_it_waits_as_long_as_pimoroni() {
        for (profile, short_waits) in [
            (PanelProfile::inky_impression_4_spectra(), 3),
            (PanelProfile::inky_impression_73_spectra(), 4),
        ] {
            let f = IndexedFrame::filled(profile.width, profile.height, Colour::Yellow);
            let mut p = E6xx::new(Silent::default(), profile).unwrap();
            let stats = p.show(&f, RefreshSpeed::Fast).unwrap();
            assert_eq!(stats.warnings.len(), 1, "{:?}", stats.warnings);
            assert!(stats.warnings[0].contains("did not go busy after DRF"));
            let hal = p.into_hal();
            // The reset (0.06 s), the waits of 0.3 s, and 40 s for the refresh.
            assert_eq!(
                hal.slept,
                Duration::from_millis(60 + short_waits * 300 + 40_000)
            );
            assert!(!hal.cs1, "BCM 16 is button C on this HAT");
        }
    }
}

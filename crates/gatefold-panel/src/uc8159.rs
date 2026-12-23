//! Driver for the UC8159 controller of the 7-colour (ACeP) panels: the Inky
//! Impression 5.7" (600 × 448) and the first Inky Impression 4" (640 × 400).
//!
//! The command sequence is adapted from Pimoroni's `inky` library,
//! `inky/inky_uc8159.py` (MIT License, Copyright (c) 2018 Pimoroni Ltd.).
//! The test `tests/pimoroni_transcript.rs` checks that this driver sends the
//! same pin changes and bytes as that library (version 2.8.0).
//!
//! One thing is different on purpose: the busy line. Pimoroni reads the line
//! one time, immediately after a command. The panel pulls the line low about
//! 15 ms later, so Pimoroni always finds it high and sleeps for a fixed time
//! (32 s for a refresh). On the owner's 5.7" panel a refresh takes 38.9 s
//! (measured on 2026-12-22), so Pimoroni sends POF before the refresh ends.
//! This driver waits for the line to go low and then for the panel to
//! release it.

use std::time::{Duration, Instant};

use crate::hal::{Hal, Line};
use crate::profile::DriverKind;
use crate::{Colour, IndexedFrame, Panel, PanelError, PanelProfile, RefreshSpeed, RefreshStats};

mod cmd {
    pub const PSR: u8 = 0x00;
    pub const PWR: u8 = 0x01;
    pub const POF: u8 = 0x02;
    pub const PFS: u8 = 0x03;
    pub const PON: u8 = 0x04;
    pub const DTM1: u8 = 0x10;
    pub const DRF: u8 = 0x12;
    pub const PLL: u8 = 0x30;
    pub const TSE: u8 = 0x41;
    pub const CDI: u8 = 0x50;
    pub const TCON: u8 = 0x60;
    pub const TRES: u8 = 0x61;
    pub const DAM: u8 = 0x65;
    pub const PWS: u8 = 0xE3;
}

/// Largest single SPI write. The kernel spidev buffer is 4096 bytes by default.
const SPI_CHUNK: usize = 4096;
/// Poll interval while the driver waits for the panel to pull busy low. The
/// busy pulse after PON is about 35 ms long.
const ASSERT_POLL: Duration = Duration::from_millis(2);
/// Poll interval while the panel is busy.
const BUSY_POLL: Duration = Duration::from_millis(10);
/// The panel pulls busy low about 15 ms after a command (measured).
const ASSERT_WINDOW: Duration = Duration::from_millis(300);
/// A refresh takes about 39 s on the 5.7" panel.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(60);

pub struct Uc8159<H: Hal> {
    hal: H,
    profile: PanelProfile,
    border: Colour,
    /// Bits 7 and 6 of the PSR register.
    resolution_setting: u8,
}

impl<H: Hal> Uc8159<H> {
    /// `profile` must be a UC8159 profile: 600 × 448 or 640 × 400.
    pub fn new(hal: H, profile: PanelProfile) -> Result<Self, PanelError> {
        let resolution_setting = match (profile.driver, profile.width, profile.height) {
            (DriverKind::Uc8159, 600, 448) => 0b11,
            (DriverKind::Uc8159, 640, 400) => 0b10,
            _ => {
                return Err(PanelError::Unsupported(format!(
                    "the UC8159 driver cannot drive {} ({} × {})",
                    profile.name, profile.width, profile.height
                )));
            }
        };
        Ok(Self {
            hal,
            profile,
            border: Colour::White,
            resolution_setting,
        })
    }

    pub fn into_hal(self) -> H {
        self.hal
    }

    /// One SPI write with its own chip-select pulse, as Pimoroni's
    /// `_spi_write` does it.
    fn write(&mut self, data_mode: bool, bytes: &[u8]) -> Result<(), PanelError> {
        self.hal.set(Line::Cs0, false)?;
        self.hal.set(Line::Dc, data_mode)?;
        for chunk in bytes.chunks(SPI_CHUNK) {
            self.hal.spi_write(chunk)?;
        }
        self.hal.set(Line::Cs0, true)
    }

    fn command(&mut self, command: u8, data: Option<&[u8]>) -> Result<(), PanelError> {
        self.write(false, &[command])?;
        if let Some(data) = data {
            self.write(true, data)?;
        }
        Ok(())
    }

    /// Wait while the panel holds the busy line low. Returns `false` on a
    /// timeout. The time is the sum of the sleeps, so a [`Hal`] that does
    /// not block still stops.
    fn wait_released(&mut self, timeout: Duration) -> Result<bool, PanelError> {
        let mut waited = Duration::ZERO;
        while self.hal.busy()? {
            if waited >= timeout {
                return Ok(false);
            }
            self.hal.sleep(BUSY_POLL);
            waited += BUSY_POLL;
        }
        Ok(true)
    }

    /// Wait for the panel to pull the busy line low. Returns `false` if it
    /// did not do so within [`ASSERT_WINDOW`].
    fn wait_asserted(&mut self) -> Result<bool, PanelError> {
        let mut waited = Duration::ZERO;
        while !self.hal.busy()? {
            if waited >= ASSERT_WINDOW {
                return Ok(false);
            }
            self.hal.sleep(ASSERT_POLL);
            waited += ASSERT_POLL;
        }
        Ok(true)
    }

    /// After PON and POF: the panel is busy for about 40 ms to 60 ms. A
    /// pulse that the driver did not see is not a fault, because the window
    /// is much longer than the pulse.
    fn short_busy(&mut self, what: &str, warnings: &mut Vec<String>) -> Result<(), PanelError> {
        if self.wait_asserted()? && !self.wait_released(Duration::from_secs(1))? {
            warnings.push(format!("the panel was busy for more than 1 s after {what}"));
        }
        Ok(())
    }

    fn setup(&mut self, warnings: &mut Vec<String>) -> Result<(), PanelError> {
        use cmd::*;

        self.hal.set(Line::Reset, false)?;
        self.hal.sleep(Duration::from_millis(100));
        self.hal.set(Line::Reset, true)?;
        self.hal.sleep(Duration::from_millis(100));
        if !self.wait_released(Duration::from_secs(1))? {
            warnings.push("the panel was busy for more than 1 s after the reset".into());
        }

        let (w, h) = (self.profile.width as u16, self.profile.height as u16);
        let tres = [(w >> 8) as u8, w as u8, (h >> 8) as u8, h as u8];
        // LUT from the flash of the panel, gate scan up, source shift right,
        // DC-DC converter on, no soft reset. The second byte selects 7 colours.
        let psr = [(self.resolution_setting << 6) | 0b10_1111, 0x08];
        let border = self
            .profile
            .native_codes()
            .get(self.border.code() as usize)
            .copied()
            .flatten()
            .unwrap_or(1);
        let cdi = [(border << 5) | 0x17];
        let init: [(u8, &[u8]); 10] = [
            (TRES, &tres),
            (PSR, &psr),
            (PWR, &[0x37, 0x00, 0x23, 0x23]),
            (PLL, &[0x3C]),
            (TSE, &[0x00]),
            (CDI, &cdi),
            (TCON, &[0x22]),
            (DAM, &[0x00]),
            (PWS, &[0xAA]),
            (PFS, &[0x00]),
        ];
        for (command, data) in init {
            self.command(command, Some(data))?;
        }
        Ok(())
    }
}

/// Pack the frame at 4 bits per pixel, row by row, the first pixel of each
/// pair in the high nibble. Each Gatefold colour code becomes the native
/// code of the controller.
pub fn pack(frame: &IndexedFrame, profile: &PanelProfile) -> Result<Vec<u8>, PanelError> {
    let lut = profile.native_codes();
    let native = |code: u8| {
        lut.get(code as usize)
            .copied()
            .flatten()
            .ok_or(PanelError::BadColour(code))
    };
    let mut out = Vec::with_capacity(frame.pixels().len().div_ceil(2));
    for pair in frame.pixels().chunks(2) {
        let hi = native(pair[0])?;
        let lo = match pair.get(1) {
            Some(&c) => native(c)?,
            None => 0,
        };
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

impl<H: Hal + Send> Panel for Uc8159<H> {
    fn profile(&self) -> &PanelProfile {
        &self.profile
    }

    /// The panel has one speed: `_speed` has no effect.
    fn show(
        &mut self,
        frame: &IndexedFrame,
        _speed: RefreshSpeed,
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
        let data = pack(frame, &self.profile)?;
        let mut stats = RefreshStats::default();
        let start = Instant::now();

        self.setup(&mut stats.warnings)?;
        stats.setup = start.elapsed();

        let t = Instant::now();
        self.command(cmd::DTM1, Some(&data))?;
        stats.transfer = t.elapsed();

        self.command(cmd::PON, None)?;
        self.short_busy("PON", &mut stats.warnings)?;

        // Do not send POF during the refresh: wait until the panel releases
        // the busy line.
        let t = Instant::now();
        self.command(cmd::DRF, None)?;
        if !self.wait_asserted()? {
            stats
                .warnings
                .push("the panel did not go busy after DRF: no refresh".into());
        } else if !self.wait_released(REFRESH_TIMEOUT)? {
            stats.warnings.push(format!(
                "refresh timed out after {:.0} s",
                REFRESH_TIMEOUT.as_secs_f32()
            ));
        }
        stats.refresh = t.elapsed();

        self.command(cmd::POF, None)?;
        self.short_busy("POF", &mut stats.warnings)?;

        stats.total = start.elapsed();
        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hal::{Event, RecordingHal};

    fn panel() -> Uc8159<RecordingHal> {
        Uc8159::new(RecordingHal::default(), PanelProfile::inky_impression_57()).unwrap()
    }

    #[test]
    fn pack_translates_to_native_codes() {
        let profile = PanelProfile::inky_impression_57();
        let mut f = IndexedFrame::filled(600, 448, Colour::White);
        f.set(0, 0, Colour::Red); // native 4
        f.set(1, 0, Colour::Orange); // native 6
        f.set(599, 447, Colour::Green); // native 2
        let data = pack(&f, &profile).unwrap();
        assert_eq!(data.len(), 134_400);
        assert_eq!(data[0], 0x46);
        assert_eq!(data[1], 0x11);
        assert_eq!(*data.last().unwrap(), 0x12);
    }

    #[test]
    fn refuses_a_wrong_size_and_a_wrong_profile() {
        let mut p = panel();
        let big = IndexedFrame::filled(1600, 1200, Colour::White);
        assert!(matches!(
            p.show(&big, RefreshSpeed::Normal),
            Err(PanelError::FrameSize {
                want_w: 600,
                want_h: 448,
                ..
            })
        ));
        assert!(p.into_hal().events.is_empty());
        assert!(matches!(
            Uc8159::new(RecordingHal::default(), PanelProfile::inky_impression_13()),
            Err(PanelError::Unsupported(_))
        ));
    }

    #[test]
    fn the_4_inch_panel_sets_its_own_resolution() {
        let profile = PanelProfile::inky_impression_4();
        let mut p = Uc8159::new(RecordingHal::default(), profile).unwrap();
        let f = IndexedFrame::filled(640, 400, Colour::White);
        assert!(
            p.show(&f, RefreshSpeed::Normal)
                .unwrap()
                .warnings
                .is_empty()
        );
        let spi: Vec<Vec<u8>> = p
            .into_hal()
            .events
            .into_iter()
            .filter_map(|e| match e {
                Event::Spi(d) => Some(d),
                _ => None,
            })
            .collect();
        // TRES 640 × 400, then PSR with resolution setting 0b10.
        assert_eq!(spi[0], [0x61]);
        assert_eq!(spi[1], [0x02, 0x80, 0x01, 0x90]);
        assert_eq!(spi[2], [0x00]);
        assert_eq!(spi[3], [0xAF, 0x08]);
    }

    #[test]
    fn never_touches_the_second_chip_select() {
        let mut p = panel();
        let f = IndexedFrame::reference_pattern(600, 448, &Colour::ACEP7);
        p.show(&f, RefreshSpeed::Normal).unwrap();
        assert!(!p.into_hal().events.iter().any(|e| matches!(
            e,
            Event::Set {
                line: Line::Cs1,
                ..
            }
        )));
    }

    #[test]
    fn a_panel_that_does_not_go_busy_gives_a_warning() {
        /// A panel that is not there: the busy line stays high.
        #[derive(Default)]
        struct Dead;
        impl Hal for Dead {
            fn set(&mut self, _: Line, _: bool) -> Result<(), PanelError> {
                Ok(())
            }
            fn busy(&mut self) -> Result<bool, PanelError> {
                Ok(false)
            }
            fn spi_write(&mut self, _: &[u8]) -> Result<(), PanelError> {
                Ok(())
            }
            fn sleep(&mut self, _: Duration) {}
        }
        let mut p = Uc8159::new(Dead, PanelProfile::inky_impression_57()).unwrap();
        let f = IndexedFrame::filled(600, 448, Colour::White);
        let stats = p.show(&f, RefreshSpeed::Normal).unwrap();
        assert_eq!(stats.warnings.len(), 1);
        assert!(stats.warnings[0].contains("did not go busy after DRF"));
    }

    #[test]
    fn a_panel_that_stays_busy_times_out() {
        /// The busy line is stuck low.
        struct Stuck;
        impl Hal for Stuck {
            fn set(&mut self, _: Line, _: bool) -> Result<(), PanelError> {
                Ok(())
            }
            fn busy(&mut self) -> Result<bool, PanelError> {
                Ok(true)
            }
            fn spi_write(&mut self, _: &[u8]) -> Result<(), PanelError> {
                Ok(())
            }
            fn sleep(&mut self, _: Duration) {}
        }
        let mut p = Uc8159::new(Stuck, PanelProfile::inky_impression_57()).unwrap();
        let f = IndexedFrame::filled(600, 448, Colour::White);
        let stats = p.show(&f, RefreshSpeed::Normal).unwrap();
        // Reset, PON, DRF and POF each give one warning, and the call ends.
        assert_eq!(stats.warnings.len(), 4, "{:?}", stats.warnings);
        assert!(stats.warnings[2].contains("refresh timed out"));
    }
}

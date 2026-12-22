//! Driver for the AC073TC1A controller of the Inky Impression 7.3" with 7
//! colours (ACeP, 800 × 480).
//!
//! The command sequence is adapted from Pimoroni's `inky` library,
//! `inky/inky_ac073tc1a.py` (MIT License, Copyright (c) 2018 Pimoroni Ltd.).
//! The test `tests/pimoroni_transcript.rs` checks that this driver sends the
//! same pin changes and bytes as that library (version 2.8.0).
//!
//! **Not tested on a panel.** The project does not have this panel. The
//! busy waits are in [`crate::busy`].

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
    pub const DTM: u8 = 0x10;
    pub const DRF: u8 = 0x12;
    pub const IPC: u8 = 0x13;
    pub const PLL: u8 = 0x30;
    pub const TSE: u8 = 0x41;
    pub const CDI: u8 = 0x50;
    pub const TCON: u8 = 0x60;
    pub const TRES: u8 = 0x61;
    pub const VDCS: u8 = 0x82;
    pub const T_VDCS: u8 = 0x84;
    pub const AGID: u8 = 0x86;
    pub const CMDH: u8 = 0xAA;
    pub const CCSET: u8 = 0xE0;
    pub const PWS: u8 = 0xE3;
    pub const TSSET: u8 = 0xE6;
}

/// Largest single SPI write. The kernel spidev buffer is 4096 bytes by default.
const SPI_CHUNK: usize = 4096;
/// The fixed waits of Pimoroni's driver.
const AFTER_RESET: Duration = Duration::from_millis(1000);
const AFTER_POWER: Duration = Duration::from_millis(400);
/// Pimoroni: "41 seconds in testing".
const REFRESH: Duration = Duration::from_secs(45);

pub struct Ac073tc1a<H: Hal> {
    hal: H,
    profile: PanelProfile,
    border: Colour,
}

impl<H: Hal> Ac073tc1a<H> {
    /// `profile` must be the AC073TC1A profile: 800 × 480.
    pub fn new(hal: H, profile: PanelProfile) -> Result<Self, PanelError> {
        if (profile.driver, profile.width, profile.height) != (DriverKind::Ac073tc1a, 800, 480) {
            return Err(PanelError::Unsupported(format!(
                "the AC073TC1A driver cannot drive {} ({} × {})",
                profile.name, profile.width, profile.height
            )));
        }
        Ok(Self {
            hal,
            profile,
            border: Colour::White,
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

    fn setup(&mut self, warnings: &mut Vec<String>) -> Result<(), PanelError> {
        use cmd::*;

        // Two reset pulses. The wait after the second one is the busy wait.
        let pulse = Duration::from_millis(100);
        self.hal.set(Line::Reset, false)?;
        self.hal.sleep(pulse);
        self.hal.set(Line::Reset, true)?;
        self.hal.sleep(pulse);
        self.hal.set(Line::Reset, false)?;
        self.hal.sleep(pulse);
        self.hal.set(Line::Reset, true)?;
        busy::settle(&mut self.hal, AFTER_RESET, "the reset", warnings)?;

        let border = self
            .profile
            .native_codes()
            .get(self.border.code() as usize)
            .copied()
            .flatten()
            .unwrap_or(1);
        let cdi = [(border << 5) | 0x17];
        let init: [(u8, &[u8]); 19] = [
            (CMDH, &[0x49, 0x55, 0x20, 0x08, 0x09, 0x18]),
            (PWR, &[0x3F, 0x00, 0x32, 0x2A, 0x0E, 0x2A]),
            (PSR, &[0x5F, 0x69]),
            (POFS, &[0x00, 0x54, 0x00, 0x44]),
            (BTST1, &[0x40, 0x1F, 0x1F, 0x2C]),
            (BTST2, &[0x6F, 0x1F, 0x16, 0x25]),
            (BTST3, &[0x6F, 0x1F, 0x1F, 0x22]),
            (IPC, &[0x00, 0x04]),
            (PLL, &[0x02]),
            (TSE, &[0x00]),
            (CDI, &cdi),
            (TCON, &[0x02, 0x00]),
            (TRES, &[0x03, 0x20, 0x01, 0xE0]),
            (VDCS, &[0x1E]),
            (T_VDCS, &[0x00]),
            (AGID, &[0x00]),
            (PWS, &[0x2F]),
            (CCSET, &[0x00]),
            (TSSET, &[0x00]),
        ];
        for (command, data) in init {
            self.command(command, Some(data))?;
        }
        Ok(())
    }
}

impl<H: Hal + Send> Panel for Ac073tc1a<H> {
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
        let data = crate::uc8159::pack(frame, &self.profile)?;
        let mut stats = RefreshStats::default();
        let start = Instant::now();

        self.setup(&mut stats.warnings)?;
        stats.setup = start.elapsed();

        let t = Instant::now();
        self.command(cmd::DTM, Some(&data))?;
        stats.transfer = t.elapsed();

        self.command(cmd::PON, None)?;
        busy::settle(&mut self.hal, AFTER_POWER, "PON", &mut stats.warnings)?;

        let t = Instant::now();
        self.command(cmd::DRF, Some(&[0x00]))?;
        busy::refresh(&mut self.hal, REFRESH, &mut stats.warnings)?;
        stats.refresh = t.elapsed();

        self.command(cmd::POF, Some(&[0x00]))?;
        busy::settle(&mut self.hal, AFTER_POWER, "POF", &mut stats.warnings)?;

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
    fn refuses_a_wrong_size_and_a_wrong_profile() {
        assert!(Ac073tc1a::new(Silent::default(), PanelProfile::inky_impression_57()).is_err());
        assert!(
            Ac073tc1a::new(
                Silent::default(),
                PanelProfile::inky_impression_73_spectra()
            )
            .is_err()
        );
        let mut p = Ac073tc1a::new(Silent::default(), PanelProfile::inky_impression_73()).unwrap();
        let f = IndexedFrame::filled(600, 448, Colour::White);
        assert!(matches!(
            p.show(&f, RefreshSpeed::Normal),
            Err(PanelError::FrameSize { .. })
        ));
    }

    #[test]
    fn with_no_busy_signal_it_waits_as_long_as_pimoroni() {
        let mut p = Ac073tc1a::new(Silent::default(), PanelProfile::inky_impression_73()).unwrap();
        let f = IndexedFrame::filled(800, 480, Colour::Orange);
        let stats = p.show(&f, RefreshSpeed::Normal).unwrap();
        assert_eq!(stats.warnings.len(), 1, "{:?}", stats.warnings);
        assert!(stats.warnings[0].contains("did not go busy after DRF"));
        let hal = p.into_hal();
        // The reset pulses (0.3 s), then 1 s, 0.4 s, 45 s and 0.4 s.
        assert_eq!(
            hal.slept,
            Duration::from_millis(300 + 1000 + 400 + 45_000 + 400)
        );
        assert!(!hal.cs1, "BCM 16 is button C on this HAT");
    }
}

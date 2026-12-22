//! Panel support for Gatefold.
//!
//! This crate knows about e-paper hardware and nothing else:
//!
//! - [`IndexedFrame`]: one byte for each pixel, holding the panel's native
//!   colour code.
//! - [`PanelProfile`]: size, palette, refresh speeds and button pins of a panel.
//! - [`eeprom`]: reads the Inky HAT EEPROM to select a profile.
//! - [`El133uf1`]: the driver for the Inky Impression 13.3" (Spectra 6).
//! - [`Uc8159`]: the driver for the 7-colour Inky Impression 5.7" and 4".
//! - [`open`]: the driver for a profile, on the real GPIO and SPI.
//! - [`Simulator`]: writes a PNG instead of driving hardware.
//! - [`gfb`]: the `.gfb` frame file.
//! - [`PanelWorker`]: the thread that owns the panel, with one frame slot.
//!
//! The driver sequences are adapted from Pimoroni's `inky` library
//! (MIT License, Copyright (c) 2018 Pimoroni Ltd.).

pub mod ac073tc1a;
mod busy;
pub mod buttons;
pub mod colour;
pub mod e6xx;
pub mod eeprom;
pub mod el133uf1;
pub mod frame;
pub mod gfb;
pub mod hal;
pub mod profile;
pub mod simulator;
pub mod uc8159;
pub mod worker;

use std::time::Duration;

pub use ac073tc1a::Ac073tc1a;
pub use colour::Colour;
pub use e6xx::E6xx;
pub use el133uf1::El133uf1;
pub use frame::IndexedFrame;
pub use profile::PanelProfile;
pub use simulator::Simulator;
pub use uc8159::Uc8159;
pub use worker::{PanelWorker, ShowRequest};

/// Refresh speed. The EL133UF1 sets it with the PLL register (0x30). A panel
/// with one speed, such as the 7-colour panels, ignores it (see
/// [`PanelProfile::speeds`]).
///
/// Measured on a Pi Zero 2 W on 2026-12-19: NORMAL 26.35 s, MEDIUM 12.12 s,
/// FAST 7.81 s of panel time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RefreshSpeed {
    /// Pimoroni's default. Dynamic frame rate. Best colour.
    Normal,
    /// Fixed 75 Hz.
    Medium,
    /// Fixed 120 Hz. Pimoroni: "faster speeds reduce colour saturation,
    /// especially blue and green".
    Fast,
}

impl RefreshSpeed {
    pub const ALL: [RefreshSpeed; 3] = [Self::Normal, Self::Medium, Self::Fast];

    /// Value for the PLL register of the Spectra 6 controllers (EL133UF1,
    /// E640 and E673).
    pub fn pll(self) -> u8 {
        match self {
            Self::Normal => 0x08,
            Self::Medium => 0x04,
            Self::Fast => 0x07,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Medium => "medium",
            Self::Fast => "fast",
        }
    }
}

impl std::str::FromStr for RefreshSpeed {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "normal" => Ok(Self::Normal),
            "medium" => Ok(Self::Medium),
            "fast" => Ok(Self::Fast),
            other => Err(format!(
                "unknown refresh speed '{other}' (use normal, medium or fast)"
            )),
        }
    }
}

/// Times of one refresh, as measured by the driver.
#[derive(Clone, Debug, Default)]
pub struct RefreshStats {
    /// Reset and init sequence.
    pub setup: Duration,
    /// Time to send the frame data over SPI.
    pub transfer: Duration,
    /// Time from DRF (display refresh) until the busy line clears.
    pub refresh: Duration,
    /// Whole `show` call.
    pub total: Duration,
    /// Non-fatal problems, for example a busy wait that timed out.
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum PanelError {
    #[error("frame is {got_w}×{got_h}, panel needs {want_w}×{want_h}")]
    FrameSize {
        got_w: u32,
        got_h: u32,
        want_w: u32,
        want_h: u32,
    },
    #[error("frame has colour code {0}, which this panel does not have")]
    BadColour(u8),
    #[error("{0}")]
    Unsupported(String),
    #[error("GPIO: {0}")]
    Gpio(String),
    #[error("SPI: {0}")]
    Spi(#[source] std::io::Error),
    #[error("I²C: {0}")]
    I2c(String),
    #[error("PNG: {0}")]
    Png(String),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

/// A panel that can show a frame.
pub trait Panel: Send {
    fn profile(&self) -> &PanelProfile;

    /// Show `frame` and block until the panel completes the refresh.
    fn show(
        &mut self,
        frame: &IndexedFrame,
        speed: RefreshSpeed,
    ) -> Result<RefreshStats, PanelError>;
}

/// Open the driver for `profile` on the GPIO and SPI of this computer, with
/// the wiring of its HAT.
#[cfg(target_os = "linux")]
pub fn open(profile: PanelProfile) -> Result<Box<dyn Panel>, PanelError> {
    use profile::DriverKind;

    let hal = hal::LinuxHal::open(hal::Wiring::for_driver(profile.driver))?;
    Ok(match profile.driver {
        DriverKind::El133uf1 => Box::new(El133uf1::new(hal)),
        DriverKind::Uc8159 => Box::new(Uc8159::new(hal, profile)?),
        DriverKind::Ac073tc1a => Box::new(Ac073tc1a::new(hal, profile)?),
        DriverKind::E640 | DriverKind::E673 => Box::new(E6xx::new(hal, profile)?),
    })
}

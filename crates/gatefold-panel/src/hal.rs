//! The hardware layer under the panel driver.
//!
//! The driver only uses [`Hal`]. [`LinuxHal`] drives real GPIO and SPI.
//! [`RecordingHal`] records every action, for tests.

use std::time::Duration;

use crate::PanelError;
use crate::profile::DriverKind;

/// An output line of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Cs0,
    Cs1,
    Dc,
    Reset,
}

impl Line {
    pub fn name(self) -> &'static str {
        match self {
            Line::Cs0 => "cs0",
            Line::Cs1 => "cs1",
            Line::Dc => "dc",
            Line::Reset => "reset",
        }
    }
}

pub trait Hal {
    /// Set an output line high (`true`) or low (`false`).
    fn set(&mut self, line: Line, high: bool) -> Result<(), PanelError>;
    /// `true` while the panel is busy (the busy line is active-low).
    fn busy(&mut self) -> Result<bool, PanelError>;
    /// Write bytes on SPI. The caller keeps each write to 4096 bytes or less.
    fn spi_write(&mut self, data: &[u8]) -> Result<(), PanelError>;
    fn sleep(&mut self, d: Duration);
}

/// GPIO pins (BCM) and devices of an Inky Impression HAT.
#[derive(Clone, Debug)]
pub struct Wiring {
    pub gpio_chip: String,
    pub spi_device: String,
    pub cs0: u32,
    /// The chip select of the second controller. Only the 13.3" has one.
    /// On the smaller HATs, BCM 16 is button C: the driver must not claim
    /// it as an output.
    pub cs1: Option<u32>,
    pub dc: u32,
    pub reset: u32,
    pub busy: u32,
    pub spi_hz: u32,
}

impl Default for Wiring {
    /// Inky Impression 13.3" wiring, from Pimoroni's driver.
    fn default() -> Self {
        Self {
            gpio_chip: "/dev/gpiochip0".into(),
            spi_device: "/dev/spidev0.0".into(),
            cs0: 26,
            cs1: Some(16),
            dc: 22,
            reset: 27,
            busy: 17,
            spi_hz: 10_000_000,
        }
    }
}

impl Wiring {
    /// The wiring of the HAT that uses this driver, from Pimoroni's drivers.
    pub fn for_driver(driver: DriverKind) -> Self {
        match driver {
            DriverKind::El133uf1 => Self::default(),
            DriverKind::Uc8159 => Self::one_controller(3_000_000),
            DriverKind::Ac073tc1a => Self::one_controller(5_000_000),
            DriverKind::E640 | DriverKind::E673 => Self::one_controller(10_000_000),
        }
    }

    /// A HAT with one controller: chip select on BCM 8. The overlay
    /// `spi0-0cs` keeps the kernel away from this pin.
    fn one_controller(spi_hz: u32) -> Self {
        Self {
            cs0: 8,
            cs1: None,
            spi_hz,
            ..Self::default()
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::LinuxHal;

#[cfg(target_os = "linux")]
mod linux {
    use std::io::Write;
    use std::time::Duration;

    use gpiocdev::Request;
    use gpiocdev::line::{Bias, Value};
    use spidev::{SpiModeFlags, Spidev, SpidevOptions};

    use super::{Hal, Line, Wiring};
    use crate::PanelError;

    pub struct LinuxHal {
        wiring: Wiring,
        gpio: Request,
        spi: Spidev,
    }

    impl LinuxHal {
        /// Claim the GPIO lines and open SPI. Idle levels match Pimoroni's
        /// driver: CS high, DC low, reset high.
        pub fn open(wiring: Wiring) -> Result<Self, PanelError> {
            let mut lines = Request::builder();
            lines
                .on_chip(&wiring.gpio_chip)
                .with_consumer("gatefold-panel")
                .with_line(wiring.cs0)
                .as_output(Value::Active);
            if let Some(cs1) = wiring.cs1 {
                lines.with_line(cs1).as_output(Value::Active);
            }
            let gpio = lines
                .with_line(wiring.dc)
                .as_output(Value::Inactive)
                .with_line(wiring.reset)
                .as_output(Value::Active)
                .with_line(wiring.busy)
                .as_input()
                .with_bias(Bias::PullUp)
                .request()
                .map_err(|e| PanelError::Gpio(e.to_string()))?;
            let mut spi = Spidev::open(&wiring.spi_device).map_err(PanelError::Spi)?;
            spi.configure(
                &SpidevOptions::new()
                    .bits_per_word(8)
                    .max_speed_hz(wiring.spi_hz)
                    .mode(SpiModeFlags::SPI_MODE_0)
                    .build(),
            )
            .map_err(PanelError::Spi)?;
            Ok(Self { wiring, gpio, spi })
        }

        fn offset(&self, line: Line) -> Result<u32, PanelError> {
            match line {
                Line::Cs0 => Ok(self.wiring.cs0),
                Line::Cs1 => self
                    .wiring
                    .cs1
                    .ok_or_else(|| PanelError::Gpio("this HAT has no second chip select".into())),
                Line::Dc => Ok(self.wiring.dc),
                Line::Reset => Ok(self.wiring.reset),
            }
        }
    }

    impl Hal for LinuxHal {
        fn set(&mut self, line: Line, high: bool) -> Result<(), PanelError> {
            let value = if high { Value::Active } else { Value::Inactive };
            self.gpio
                .set_value(self.offset(line)?, value)
                .map_err(|e| PanelError::Gpio(e.to_string()))
        }

        fn busy(&mut self) -> Result<bool, PanelError> {
            let v = self
                .gpio
                .value(self.wiring.busy)
                .map_err(|e| PanelError::Gpio(e.to_string()))?;
            Ok(v == Value::Inactive)
        }

        fn spi_write(&mut self, data: &[u8]) -> Result<(), PanelError> {
            self.spi.write_all(data).map_err(PanelError::Spi)
        }

        fn sleep(&mut self, d: Duration) {
            std::thread::sleep(d);
        }
    }
}

/// One recorded action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Set { line: Line, high: bool },
    Spi(Vec<u8>),
    Sleep(Duration),
}

/// A [`Hal`] that records actions and never blocks.
///
/// The busy line reports "busy" one time after each DRF command (0x12), so the
/// refresh wait completes. At all other times it reports "ready".
#[derive(Default)]
pub struct RecordingHal {
    pub events: Vec<Event>,
    busy_once: bool,
    dc_high: bool,
}

impl Hal for RecordingHal {
    fn set(&mut self, line: Line, high: bool) -> Result<(), PanelError> {
        if line == Line::Dc {
            self.dc_high = high;
        }
        self.events.push(Event::Set { line, high });
        Ok(())
    }

    fn busy(&mut self) -> Result<bool, PanelError> {
        Ok(std::mem::take(&mut self.busy_once))
    }

    fn spi_write(&mut self, data: &[u8]) -> Result<(), PanelError> {
        assert!(
            data.len() <= 4096,
            "SPI write of {} bytes is more than 4096",
            data.len()
        );
        if !self.dc_high && data == [0x12] {
            self.busy_once = true;
        }
        self.events.push(Event::Spi(data.to_vec()));
        Ok(())
    }

    fn sleep(&mut self, d: Duration) {
        self.events.push(Event::Sleep(d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_13_inch_claims_bcm_16() {
        let big = Wiring::for_driver(DriverKind::El133uf1);
        assert_eq!((big.cs0, big.cs1), (26, Some(16)));
        let small = Wiring::for_driver(DriverKind::Uc8159);
        assert_eq!((small.cs0, small.cs1), (8, None));
        assert_eq!((small.dc, small.reset, small.busy), (22, 27, 17));
        assert_eq!(small.spi_hz, 3_000_000);
        // Each HAT but the 13.3" has button C on BCM 16.
        for (driver, hz) in [
            (DriverKind::Ac073tc1a, 5_000_000),
            (DriverKind::E640, 10_000_000),
            (DriverKind::E673, 10_000_000),
        ] {
            let w = Wiring::for_driver(driver);
            assert_eq!((w.cs0, w.cs1, w.spi_hz), (8, None, hz));
        }
    }
}

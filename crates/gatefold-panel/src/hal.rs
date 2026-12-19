//! The hardware layer under the panel driver.
//!
//! The driver only uses [`Hal`]. [`LinuxHal`] drives real GPIO and SPI.
//! [`RecordingHal`] records every action, for tests.

use std::time::Duration;

use crate::PanelError;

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

/// GPIO pins (BCM) and devices of an EL133UF1 HAT.
#[derive(Clone, Debug)]
pub struct Wiring {
    pub gpio_chip: String,
    pub spi_device: String,
    pub cs0: u32,
    pub cs1: u32,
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
            cs1: 16,
            dc: 22,
            reset: 27,
            busy: 17,
            spi_hz: 10_000_000,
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
            let gpio = Request::builder()
                .on_chip(&wiring.gpio_chip)
                .with_consumer("gatefold-panel")
                .with_line(wiring.cs0)
                .as_output(Value::Active)
                .with_line(wiring.cs1)
                .as_output(Value::Active)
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

        fn offset(&self, line: Line) -> u32 {
            match line {
                Line::Cs0 => self.wiring.cs0,
                Line::Cs1 => self.wiring.cs1,
                Line::Dc => self.wiring.dc,
                Line::Reset => self.wiring.reset,
            }
        }
    }

    impl Hal for LinuxHal {
        fn set(&mut self, line: Line, high: bool) -> Result<(), PanelError> {
            let value = if high { Value::Active } else { Value::Inactive };
            self.gpio
                .set_value(self.offset(line), value)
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

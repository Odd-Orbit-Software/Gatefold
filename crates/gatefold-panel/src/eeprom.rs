//! The Inky HAT EEPROM (I²C address 0x50).
//!
//! Layout (little-endian, Python struct `<HHBBB22p`, 29 bytes):
//! width u16, height u16, colour u8, pcb_variant u8, display_variant u8,
//! then a Pascal string with the write time.

use crate::PanelError;

pub const ADDRESS: u16 = 0x50;
pub const LEN: usize = 29;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eeprom {
    pub width: u16,
    pub height: u16,
    pub colour: u8,
    pub pcb_variant: u8,
    pub display_variant: u8,
    pub write_time: String,
}

impl Eeprom {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < LEN {
            return None;
        }
        let len = (bytes[7] as usize).min(21);
        let write_time = String::from_utf8_lossy(&bytes[8..8 + len]).into_owned();
        Some(Self {
            width: u16::from_le_bytes([bytes[0], bytes[1]]),
            height: u16::from_le_bytes([bytes[2], bytes[3]]),
            colour: bytes[4],
            pcb_variant: bytes[5],
            display_variant: bytes[6],
            write_time,
        })
    }

    /// Pimoroni's name for a display variant, for the variants that matter.
    pub fn variant_name(&self) -> &'static str {
        match self.display_variant {
            14 => "7-Colour (UC8159)",
            15 | 16 => "7-Colour 640x400 (UC8159)",
            20 => "7-Colour 800x480 (AC073TC1A)",
            21 => "Spectra 6 13.3 1600 x 1200 (EL133UF1)",
            22 => "Spectra 6 7.3 800 x 480 (E673)",
            25 => "Spectra 6 4.0 600 x 400 (E640)",
            26 => "Spectra 6 7.3 800 x 480 (E673) AC",
            27 => "Spectra 6 13.3 1600 x 1200 (EL133UF1) AC",
            28 => "Red/Yellow wHAT (SSD2683)",
            _ => "unknown",
        }
    }
}

/// Read the EEPROM from an I²C bus, for example `/dev/i2c-1`.
#[cfg(target_os = "linux")]
pub fn read(bus: &str) -> Result<Eeprom, PanelError> {
    use i2cdev::core::I2CDevice;
    use i2cdev::linux::LinuxI2CDevice;

    let err = |e: i2cdev::linux::LinuxI2CError| PanelError::I2c(e.to_string());
    let mut dev = LinuxI2CDevice::new(bus, ADDRESS).map_err(err)?;
    // Set the 16-bit read address to 0, then read sequentially.
    dev.write(&[0x00, 0x00]).map_err(err)?;
    let mut buf = [0u8; LEN];
    dev.read(&mut buf).map_err(err)?;
    Eeprom::parse(&buf).ok_or_else(|| PanelError::I2c("short EEPROM read".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_owner_board() {
        // Values read from the owner's board on 2026-12-18.
        let mut b = vec![0x40, 0x06, 0xB0, 0x04, 6, 100, 21];
        let t = b"2025-08-15 14:35:50.7";
        b.push(t.len() as u8);
        b.extend_from_slice(t);
        b.resize(LEN, 0);
        let e = Eeprom::parse(&b).unwrap();
        assert_eq!((e.width, e.height), (1600, 1200));
        assert_eq!((e.colour, e.pcb_variant, e.display_variant), (6, 100, 21));
        assert_eq!(e.write_time, "2025-08-15 14:35:50.7");
        assert_eq!(e.variant_name(), "Spectra 6 13.3 1600 x 1200 (EL133UF1)");
    }

    #[test]
    fn rejects_short_read() {
        assert_eq!(Eeprom::parse(&[0; 10]), None);
    }
}

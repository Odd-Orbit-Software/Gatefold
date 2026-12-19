//! Panel profiles: everything Gatefold needs to know about one panel model.

use std::time::Duration;

use crate::{Colour, RefreshSpeed};

/// One palette entry: a native colour and its colour on the real panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaletteEntry {
    pub colour: Colour,
    /// Approximate sRGB of the colour on the panel. Used by the ditherer and
    /// the simulator.
    pub rgb: [u8; 3],
}

/// GPIO pins (BCM numbers) of the four buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonPins {
    pub a: u32,
    pub b: u32,
    pub c: u32,
    pub d: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverKind {
    El133uf1,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub driver: DriverKind,
    pub palette: Vec<PaletteEntry>,
    pub buttons: ButtonPins,
    /// EEPROM `display_variant` values that select this profile.
    pub display_variants: &'static [u8],
    /// Typical panel refresh time for each speed (DRF until busy clears).
    pub typical_refresh: [(RefreshSpeed, Duration); 3],
}

impl PanelProfile {
    /// Inky Impression 13.3" (2025), E Ink Spectra 6, EL133UF1.
    pub fn inky_impression_13() -> Self {
        Self {
            id: "inky-impression-13-spectra6",
            name: "Inky Impression 13.3\" (Spectra 6)",
            width: 1600,
            height: 1200,
            driver: DriverKind::El133uf1,
            palette: placeholder_spectra6_palette(),
            // Measured on the owner's board on 2026-12-19.
            buttons: ButtonPins {
                a: 5,
                b: 6,
                c: 25,
                d: 24,
            },
            display_variants: &[21, 27],
            // Measured on 2026-12-19 with the Pimoroni driver.
            typical_refresh: [
                (RefreshSpeed::Normal, Duration::from_millis(26_350)),
                (RefreshSpeed::Medium, Duration::from_millis(12_120)),
                (RefreshSpeed::Fast, Duration::from_millis(7_810)),
            ],
        }
    }

    /// All profiles that this build supports.
    pub fn all() -> Vec<Self> {
        vec![Self::inky_impression_13()]
    }

    /// The profile for an EEPROM `display_variant`, if Gatefold supports it.
    pub fn for_display_variant(variant: u8) -> Option<Self> {
        Self::all()
            .into_iter()
            .find(|p| p.display_variants.contains(&variant))
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::all().into_iter().find(|p| p.id == id)
    }

    pub fn typical_refresh(&self, speed: RefreshSpeed) -> Duration {
        self.typical_refresh
            .iter()
            .find(|(s, _)| *s == speed)
            .map(|(_, d)| *d)
            .unwrap_or_default()
    }

    pub fn rgb(&self, code: u8) -> Option<[u8; 3]> {
        self.palette
            .iter()
            .find(|e| e.colour.code() == code)
            .map(|e| e.rgb)
    }
}

/// Placeholder until the palette of the real panel is measured: Pimoroni's
/// blend of its saturated and desaturated palettes at saturation 0.5.
fn placeholder_spectra6_palette() -> Vec<PaletteEntry> {
    const DESATURATED: [[u8; 3]; 6] = [
        [0, 0, 0],
        [255, 255, 255],
        [255, 255, 0],
        [255, 0, 0],
        [0, 0, 255],
        [0, 255, 0],
    ];
    const SATURATED: [[u8; 3]; 6] = [
        [0, 0, 0],
        [161, 164, 165],
        [208, 190, 71],
        [156, 72, 75],
        [61, 59, 94],
        [58, 91, 70],
    ];
    Colour::ALL
        .into_iter()
        .enumerate()
        .map(|(i, colour)| {
            let rgb = std::array::from_fn(|c| {
                ((SATURATED[i][c] as u32 + DESATURATED[i][c] as u32) / 2) as u8
            });
            PaletteEntry { colour, rgb }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_panel_variant_selects_13_inch() {
        let p = PanelProfile::for_display_variant(21).unwrap();
        assert_eq!((p.width, p.height), (1600, 1200));
        assert!(PanelProfile::for_display_variant(27).is_some());
        assert!(PanelProfile::for_display_variant(20).is_none());
    }

    #[test]
    fn palette_has_every_colour() {
        let p = PanelProfile::inky_impression_13();
        for c in Colour::ALL {
            assert!(p.rgb(c.code()).is_some());
        }
        assert_eq!(p.rgb(Colour::White.code()), Some([208, 209, 210]));
    }
}

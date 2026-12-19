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

/// Typical panel refresh times for one speed (DRF until busy clears).
///
/// The panel is slower when it was idle: on the 13.3" the first refresh after
/// 40 s or more of idle time takes much longer than a refresh that follows
/// soon after another one. The driver powers off and resets the panel after
/// every refresh in both cases, so this comes from the panel or its
/// controller, not from driver state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshTimes {
    pub speed: RefreshSpeed,
    /// The previous refresh finished within [`PanelProfile::warm_window`].
    pub warm: Duration,
    /// The panel was idle for longer than that.
    pub cold: Duration,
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
    /// Typical panel refresh times for each speed.
    pub refresh_times: [RefreshTimes; 3],
    /// A refresh that starts within this time after the previous refresh
    /// finished uses the warm time. Measured: warm after 20 s, cold after 40 s.
    /// The exact limit is between the two, so this uses the safe value.
    pub warm_window: Duration,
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
            // Measured on 2026-12-19 on the owner's panel, with the Gatefold
            // driver. Cold: after 40-180 s idle. Warm: after 0-20 s idle.
            refresh_times: [
                RefreshTimes {
                    speed: RefreshSpeed::Normal,
                    warm: Duration::from_millis(18_720),
                    cold: Duration::from_millis(26_130),
                },
                RefreshTimes {
                    speed: RefreshSpeed::Medium,
                    warm: Duration::from_millis(12_510),
                    cold: Duration::from_millis(22_820),
                },
                RefreshTimes {
                    speed: RefreshSpeed::Fast,
                    warm: Duration::from_millis(7_610),
                    cold: Duration::from_millis(14_310),
                },
            ],
            warm_window: Duration::from_secs(20),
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

    pub fn refresh_times(&self, speed: RefreshSpeed) -> RefreshTimes {
        *self
            .refresh_times
            .iter()
            .find(|t| t.speed == speed)
            .expect("each profile has times for every speed")
    }

    /// Expected refresh time. `idle` is the time since the previous refresh
    /// finished, or `None` if there was no previous refresh.
    pub fn expected_refresh(&self, speed: RefreshSpeed, idle: Option<Duration>) -> Duration {
        let t = self.refresh_times(speed);
        match idle {
            Some(idle) if idle <= self.warm_window => t.warm,
            _ => t.cold,
        }
    }

    /// FNV-1a hash of the palette codes and colours. A frame file stores it,
    /// so a palette change makes old frames stale.
    pub fn palette_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for e in &self.palette {
            for b in [e.colour.code(), e.rgb[0], e.rgb[1], e.rgb[2]] {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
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
    fn expected_refresh_uses_warm_window() {
        let p = PanelProfile::inky_impression_13();
        let fast = RefreshSpeed::Fast;
        assert_eq!(
            p.expected_refresh(fast, None),
            Duration::from_millis(14_310)
        );
        assert_eq!(
            p.expected_refresh(fast, Some(Duration::from_secs(5))),
            Duration::from_millis(7_610)
        );
        assert_eq!(
            p.expected_refresh(fast, Some(Duration::from_secs(20))),
            Duration::from_millis(7_610)
        );
        assert_eq!(
            p.expected_refresh(fast, Some(Duration::from_secs(21))),
            Duration::from_millis(14_310)
        );
        for t in p.refresh_times {
            assert!(t.warm < t.cold, "{:?}", t.speed);
        }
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

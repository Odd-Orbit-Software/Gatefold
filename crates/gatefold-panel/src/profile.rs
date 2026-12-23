//! Panel profiles: everything Gatefold needs to know about one panel model.

use std::time::Duration;

use crate::{Colour, RefreshSpeed};

/// One palette entry: an ink, its code on the controller and its colour on
/// the real panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaletteEntry {
    pub colour: Colour,
    /// The code that the controller of this panel uses for the ink. On a
    /// Spectra 6 panel it is equal to [`Colour::code`].
    pub native: u8,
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
    /// Two controllers, two chip selects: the 13.3" Spectra 6.
    El133uf1,
    /// One controller, 7 colours (ACeP): the 5.7" and the first 4".
    Uc8159,
    /// One controller, 7 colours (ACeP): the first 7.3".
    Ac073tc1a,
    /// One controller, Spectra 6: the 4.0". A portrait panel of 400 × 600.
    E640,
    /// One controller, Spectra 6: the 7.3".
    E673,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelProfile {
    pub id: &'static str,
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    /// The diagonal of the picture area, in inches. With the size in
    /// pixels, it gives the real size of a pixel.
    pub diagonal_in: f32,
    pub driver: DriverKind,
    pub palette: Vec<PaletteEntry>,
    pub buttons: ButtonPins,
    /// EEPROM `display_variant` values that select this profile.
    pub display_variants: &'static [u8],
    /// Typical panel refresh times, one entry for each speed that the panel
    /// has. A panel with one speed has one entry, with speed NORMAL.
    pub refresh_times: Vec<RefreshTimes>,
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
            diagonal_in: 13.3,
            driver: DriverKind::El133uf1,
            palette: spectra6_palette(),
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
            refresh_times: vec![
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

    /// Inky Impression 5.7", 7 colours (ACeP), UC8159.
    pub fn inky_impression_57() -> Self {
        Self {
            id: "inky-impression-57-7colour",
            name: "Inky Impression 5.7\" (7 colour)",
            width: 600,
            // The EEPROM of the owner's board says 447. The panel and
            // Pimoroni's driver use 448.
            height: 448,
            diagonal_in: 5.7,
            driver: DriverKind::Uc8159,
            palette: acep7_palette(),
            // Measured on the owner's board on 2026-12-22.
            buttons: ButtonPins {
                a: 5,
                b: 6,
                c: 16,
                d: 24,
            },
            display_variants: &[14],
            // Measured on 2026-12-22 on the owner's panel: the busy line was
            // low for 38.88 s after DRF. The panel has one speed. Warm and
            // cold are not measured separately.
            refresh_times: vec![RefreshTimes {
                speed: RefreshSpeed::Normal,
                warm: Duration::from_millis(38_900),
                cold: Duration::from_millis(38_900),
            }],
            warm_window: Duration::from_secs(20),
        }
    }

    /// The first Inky Impression 4", 7 colours (ACeP), UC8159. Not tested on
    /// hardware: the values come from Pimoroni's driver and the 5.7" panel.
    pub fn inky_impression_4() -> Self {
        Self {
            id: "inky-impression-4-7colour",
            name: "Inky Impression 4\" (7 colour)",
            width: 640,
            height: 400,
            diagonal_in: 4.0,
            display_variants: &[15, 16],
            ..Self::inky_impression_57()
        }
    }

    /// The first Inky Impression 7.3", 7 colours (ACeP), AC073TC1A. Not
    /// tested on hardware: the values come from Pimoroni's driver.
    pub fn inky_impression_73() -> Self {
        Self {
            id: "inky-impression-73-7colour",
            name: "Inky Impression 7.3\" (7 colour)",
            width: 800,
            height: 480,
            diagonal_in: 7.3,
            driver: DriverKind::Ac073tc1a,
            palette: ac073_palette(),
            display_variants: &[20],
            // Not measured. A comment in Pimoroni's driver: "41 seconds in
            // testing".
            refresh_times: vec![RefreshTimes {
                speed: RefreshSpeed::Normal,
                warm: Duration::from_secs(41),
                cold: Duration::from_secs(41),
            }],
            ..Self::inky_impression_57()
        }
    }

    /// Inky Impression 4.0", Spectra 6, E640. Not tested on hardware: the
    /// values come from Pimoroni's driver.
    pub fn inky_impression_4_spectra() -> Self {
        Self {
            id: "inky-impression-4-spectra6",
            name: "Inky Impression 4.0\" (Spectra 6)",
            width: 600,
            height: 400,
            diagonal_in: 4.0,
            driver: DriverKind::E640,
            display_variants: &[25],
            ..Self::small_spectra()
        }
    }

    /// Inky Impression 7.3", Spectra 6, E673. Not tested on hardware: the
    /// values come from Pimoroni's driver.
    pub fn inky_impression_73_spectra() -> Self {
        Self {
            id: "inky-impression-73-spectra6",
            name: "Inky Impression 7.3\" (Spectra 6)",
            width: 800,
            height: 480,
            diagonal_in: 7.3,
            driver: DriverKind::E673,
            display_variants: &[22, 26],
            ..Self::small_spectra()
        }
    }

    /// The values that the two small Spectra 6 panels share: the inks and
    /// the speeds of the 13.3" panel, the buttons of the small HATs.
    ///
    /// The refresh times are those of the 13.3" panel. They are not
    /// measured on a small panel: they are only a first value for the
    /// progress bar of the web UI.
    fn small_spectra() -> Self {
        Self {
            buttons: Self::inky_impression_57().buttons,
            ..Self::inky_impression_13()
        }
    }

    /// All profiles that this build supports.
    pub fn all() -> Vec<Self> {
        vec![
            Self::inky_impression_13(),
            Self::inky_impression_57(),
            Self::inky_impression_4(),
            Self::inky_impression_73(),
            Self::inky_impression_4_spectra(),
            Self::inky_impression_73_spectra(),
        ]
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

    /// Pixels for each inch: about 150 for the 13.3", 131 for the 5.7",
    /// 128 for the 7.3", and 189 or 180 for the two 4" panels.
    pub fn ppi(&self) -> f32 {
        let (w, h) = (self.width as f32, self.height as f32);
        (w * w + h * h).sqrt() / self.diagonal_in
    }

    /// The refresh speeds that the panel has. A panel with one speed
    /// ignores the speed of a request.
    pub fn speeds(&self) -> Vec<RefreshSpeed> {
        self.refresh_times.iter().map(|t| t.speed).collect()
    }

    /// The times for `speed`. If the panel does not have this speed, the
    /// times of its first speed.
    pub fn refresh_times(&self, speed: RefreshSpeed) -> RefreshTimes {
        *self
            .refresh_times
            .iter()
            .find(|t| t.speed == speed)
            .or(self.refresh_times.first())
            .expect("each profile has one speed or more")
    }

    /// The inks of the panel, in palette order.
    pub fn colours(&self) -> Vec<Colour> {
        self.palette.iter().map(|e| e.colour).collect()
    }

    /// A table from a Gatefold colour code to the native code of the
    /// controller. `None`: the panel does not have this ink.
    pub fn native_codes(&self) -> [Option<u8>; 16] {
        let mut lut = [None; 16];
        for e in &self.palette {
            lut[e.colour.code() as usize] = Some(e.native);
        }
        lut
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

/// Pimoroni's blend of a saturated and a desaturated palette at saturation
/// 0.5. `colours` gives the inks in the order of their native codes.
fn blend(
    colours: &[Colour],
    native: &[u8],
    saturated: &[[u8; 3]],
    pure: &[[u8; 3]],
) -> Vec<PaletteEntry> {
    colours
        .iter()
        .enumerate()
        .map(|(i, &colour)| PaletteEntry {
            colour,
            native: native[i],
            rgb: std::array::from_fn(|c| ((saturated[i][c] as u32 + pure[i][c] as u32) / 2) as u8),
        })
        .collect()
}

/// Placeholder until the palette of the real panel is measured: the palette
/// of Pimoroni's Spectra 6 drivers.
fn spectra6_palette() -> Vec<PaletteEntry> {
    const PURE: [[u8; 3]; 6] = [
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
    blend(
        &Colour::SPECTRA6,
        &Colour::SPECTRA6.map(Colour::code),
        &SATURATED,
        &PURE,
    )
}

/// Placeholder until the palette of a real panel is measured: the palette of
/// Pimoroni's 7-colour drivers (`inky_uc8159.py`, inky 2.8.0). The native
/// codes are 0 to 6. Code 7 is "clean", which Gatefold does not use.
fn acep7_palette() -> Vec<PaletteEntry> {
    const PURE: [[u8; 3]; 7] = [
        [0, 0, 0],
        [255, 255, 255],
        [0, 255, 0],
        [0, 0, 255],
        [255, 0, 0],
        [255, 255, 0],
        [255, 140, 0],
    ];
    const SATURATED: [[u8; 3]; 7] = [
        [57, 48, 57],
        [255, 255, 255],
        [58, 91, 70],
        [61, 59, 94],
        [156, 72, 75],
        [208, 190, 71],
        [177, 106, 73],
    ];
    blend(&Colour::ACEP7, &[0, 1, 2, 3, 4, 5, 6], &SATURATED, &PURE)
}

/// Placeholder: the palette of Pimoroni's driver for the 7.3" panel with 7
/// colours (`inky_ac073tc1a.py`, inky 2.8.0). It is different from the
/// palette of the UC8159 driver.
fn ac073_palette() -> Vec<PaletteEntry> {
    const PURE: [[u8; 3]; 7] = [
        [0, 0, 0],
        [255, 255, 255],
        [0, 255, 0],
        [0, 0, 255],
        [255, 0, 0],
        [255, 255, 0],
        [255, 140, 0],
    ];
    const SATURATED: [[u8; 3]; 7] = [
        [0, 0, 0],
        [217, 242, 255],
        [3, 124, 76],
        [27, 46, 198],
        [245, 80, 34],
        [255, 255, 68],
        [239, 121, 44],
    ];
    blend(&Colour::ACEP7, &[0, 1, 2, 3, 4, 5, 6], &SATURATED, &PURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_eeprom_variant_selects_its_panel() {
        for (variant, id, size, speeds, inks) in [
            (14, "inky-impression-57-7colour", (600, 448), 1, 7),
            (15, "inky-impression-4-7colour", (640, 400), 1, 7),
            (16, "inky-impression-4-7colour", (640, 400), 1, 7),
            (20, "inky-impression-73-7colour", (800, 480), 1, 7),
            (21, "inky-impression-13-spectra6", (1600, 1200), 3, 6),
            (22, "inky-impression-73-spectra6", (800, 480), 3, 6),
            (25, "inky-impression-4-spectra6", (600, 400), 3, 6),
            (26, "inky-impression-73-spectra6", (800, 480), 3, 6),
            (27, "inky-impression-13-spectra6", (1600, 1200), 3, 6),
        ] {
            let p = PanelProfile::for_display_variant(variant).unwrap();
            assert_eq!(p.id, id, "variant {variant}");
            assert_eq!((p.width, p.height), size, "{id}");
            assert_eq!(p.speeds().len(), speeds, "{id}");
            assert_eq!(p.palette.len(), inks, "{id}");
            // Only the 13.3" HAT has button C on BCM 25.
            assert_eq!(
                p.buttons.c,
                if variant == 21 || variant == 27 {
                    25
                } else {
                    16
                }
            );
            assert_eq!(PanelProfile::by_id(id).unwrap(), p);
        }
        // A pHAT and a wHAT: not supported.
        assert!(PanelProfile::for_display_variant(1).is_none());
        assert!(PanelProfile::for_display_variant(17).is_none());
    }

    #[test]
    fn the_small_spectra_panels_use_the_inks_of_the_13_inch() {
        let big = PanelProfile::inky_impression_13();
        for p in [
            PanelProfile::inky_impression_4_spectra(),
            PanelProfile::inky_impression_73_spectra(),
        ] {
            assert_eq!(p.palette_hash(), big.palette_hash());
            assert_eq!(p.native_codes(), big.native_codes());
        }
        // The two 7-colour drivers of Pimoroni have different palettes.
        assert_ne!(
            PanelProfile::inky_impression_73().palette_hash(),
            PanelProfile::inky_impression_57().palette_hash()
        );
    }

    #[test]
    fn owner_panel_variant_selects_13_inch() {
        let p = PanelProfile::for_display_variant(21).unwrap();
        assert_eq!((p.width, p.height), (1600, 1200));
        assert!(PanelProfile::for_display_variant(27).is_some());
        assert_eq!(p.speeds(), RefreshSpeed::ALL);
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
        for t in &p.refresh_times {
            assert!(t.warm < t.cold, "{:?}", t.speed);
        }
    }

    #[test]
    fn palette_has_every_colour() {
        let p = PanelProfile::inky_impression_13();
        for c in Colour::SPECTRA6 {
            assert!(p.rgb(c.code()).is_some());
        }
        assert_eq!(p.rgb(Colour::Orange.code()), None);
        assert_eq!(p.rgb(Colour::White.code()), Some([208, 209, 210]));
        // The frame files of 1.5.0 hold this hash. A change makes every
        // stored photo frame stale.
        assert_eq!(p.palette_hash(), 0x9219_ebf4_4b40_f449);
    }

    #[test]
    fn spectra_native_codes_need_no_translation() {
        let p = PanelProfile::inky_impression_13();
        for e in &p.palette {
            assert_eq!(e.native, e.colour.code());
        }
        assert_eq!(p.native_codes()[Colour::Orange.code() as usize], None);
    }

    #[test]
    fn seven_colour_profiles() {
        let p = PanelProfile::for_display_variant(14).unwrap();
        assert_eq!((p.width, p.height), (600, 448));
        assert_eq!(p.driver, DriverKind::Uc8159);
        assert_eq!(p.colours(), Colour::ACEP7);
        // Pimoroni: BLACK 0, WHITE 1, GREEN 2, BLUE 3, RED 4, YELLOW 5, ORANGE 6.
        let lut = p.native_codes();
        assert_eq!(lut[Colour::Green.code() as usize], Some(2));
        assert_eq!(lut[Colour::Red.code() as usize], Some(4));
        assert_eq!(lut[Colour::Orange.code() as usize], Some(6));
        // int(57 * 0.5 + 0 * 0.5), as `_palette_blend(0.5)` gives.
        assert_eq!(p.rgb(Colour::Black.code()), Some([28, 24, 28]));
        assert_eq!(p.rgb(Colour::Orange.code()), Some([216, 123, 36]));
        // One speed: every request gets the same times.
        assert_eq!(p.speeds(), [RefreshSpeed::Normal]);
        assert_eq!(
            p.refresh_times(RefreshSpeed::Fast),
            p.refresh_times(RefreshSpeed::Normal)
        );
        // BCM 16 is a button here. On the 13.3" it is a chip select.
        assert_eq!(p.buttons.c, 16);

        let four = PanelProfile::for_display_variant(16).unwrap();
        assert_eq!((four.width, four.height), (640, 400));
        assert_eq!(PanelProfile::for_display_variant(15).unwrap().id, four.id);
    }

    #[test]
    fn pixel_density() {
        let ppi = |p: PanelProfile| p.ppi().round() as u32;
        assert_eq!(ppi(PanelProfile::inky_impression_13()), 150);
        assert_eq!(ppi(PanelProfile::inky_impression_57()), 131);
        assert_eq!(ppi(PanelProfile::inky_impression_4()), 189);
        assert_eq!(ppi(PanelProfile::inky_impression_73()), 128);
        assert_eq!(ppi(PanelProfile::inky_impression_4_spectra()), 180);
        assert_eq!(ppi(PanelProfile::inky_impression_73_spectra()), 128);
    }

    #[test]
    fn profile_ids_and_variants_are_unique() {
        let all = PanelProfile::all();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.id, b.id);
                assert!(
                    a.display_variants
                        .iter()
                        .all(|v| !b.display_variants.contains(v))
                );
            }
            assert_eq!(PanelProfile::by_id(a.id).unwrap().id, a.id);
        }
    }
}

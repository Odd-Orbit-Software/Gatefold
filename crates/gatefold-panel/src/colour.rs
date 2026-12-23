//! The inks of the panels, and the code of each ink in a frame.

/// One ink. The discriminant is the Gatefold code: the byte that an
/// [`IndexedFrame`](crate::IndexedFrame) and a `.gfb` file hold.
///
/// The codes of the six Spectra 6 inks are the native codes of the Spectra 6
/// controllers, which do not use code 4. Orange is an ink of the 7-colour
/// (ACeP) panels only, and it takes code 4. A driver for a panel with other
/// native codes translates them (see
/// [`PaletteEntry::native`](crate::profile::PaletteEntry)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Colour {
    Black = 0,
    White = 1,
    Yellow = 2,
    Red = 3,
    Orange = 4,
    Blue = 5,
    Green = 6,
}

impl Colour {
    /// Every ink, in code order.
    pub const ALL: [Colour; 7] = [
        Colour::Black,
        Colour::White,
        Colour::Yellow,
        Colour::Red,
        Colour::Orange,
        Colour::Blue,
        Colour::Green,
    ];

    /// The inks of a Spectra 6 panel, in the order of its native codes.
    pub const SPECTRA6: [Colour; 6] = [
        Colour::Black,
        Colour::White,
        Colour::Yellow,
        Colour::Red,
        Colour::Blue,
        Colour::Green,
    ];

    /// The inks of a 7-colour (ACeP) panel, in the order of its native codes
    /// (0 to 6).
    pub const ACEP7: [Colour; 7] = [
        Colour::Black,
        Colour::White,
        Colour::Green,
        Colour::Blue,
        Colour::Red,
        Colour::Yellow,
        Colour::Orange,
    ];

    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(code: u8) -> Option<Colour> {
        Self::ALL.into_iter().find(|c| c.code() == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Colour::Black => "black",
            Colour::White => "white",
            Colour::Yellow => "yellow",
            Colour::Red => "red",
            Colour::Orange => "orange",
            Colour::Blue => "blue",
            Colour::Green => "green",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for c in Colour::ALL {
            assert_eq!(Colour::from_code(c.code()), Some(c));
        }
        assert_eq!(Colour::from_code(4), Some(Colour::Orange));
        assert_eq!(Colour::from_code(7), None);
    }

    #[test]
    fn spectra_codes_are_the_native_codes() {
        // The EL133UF1 driver sends these codes with no translation.
        assert_eq!(Colour::SPECTRA6.map(Colour::code), [0, 1, 2, 3, 5, 6]);
        assert!(!Colour::SPECTRA6.contains(&Colour::Orange));
    }
}

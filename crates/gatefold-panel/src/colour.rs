//! The six Spectra 6 colours and their native EL133UF1 codes.

/// A Spectra 6 colour. The discriminant is the native controller code
/// (code 4 is not used by the panel).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Colour {
    Black = 0,
    White = 1,
    Yellow = 2,
    Red = 3,
    Blue = 5,
    Green = 6,
}

impl Colour {
    pub const ALL: [Colour; 6] = [
        Colour::Black,
        Colour::White,
        Colour::Yellow,
        Colour::Red,
        Colour::Blue,
        Colour::Green,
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
            Colour::Blue => "blue",
            Colour::Green => "green",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_skip_four() {
        for c in Colour::ALL {
            assert_eq!(Colour::from_code(c.code()), Some(c));
        }
        assert_eq!(Colour::from_code(4), None);
        assert_eq!(Colour::from_code(7), None);
    }
}

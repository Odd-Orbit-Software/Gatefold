//! The four buttons on the side of the panel.
//!
//! The buttons are active-low with pull-ups. The reader asks the kernel for
//! a debounce of 30 ms. It also ignores a second push of the same button
//! within [`REPEAT`], because a worn button can bounce for longer.

use std::time::{Duration, Instant};

use crate::profile::ButtonPins;

/// One of the four buttons, as Pimoroni labels them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    A,
    B,
    C,
    D,
}

impl Button {
    pub const ALL: [Button; 4] = [Button::A, Button::B, Button::C, Button::D];

    pub fn letter(self) -> char {
        match self {
            Button::A => 'A',
            Button::B => 'B',
            Button::C => 'C',
            Button::D => 'D',
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|b| s.len() == 1 && s.eq_ignore_ascii_case(&b.letter().to_string()))
    }

    fn pin(self, pins: &ButtonPins) -> u32 {
        match self {
            Button::A => pins.a,
            Button::B => pins.b,
            Button::C => pins.c,
            Button::D => pins.d,
        }
    }
}

/// Ignore a second push of one button within this time.
pub const REPEAT: Duration = Duration::from_millis(250);

/// Drops pushes that come too soon after the last push of the same button.
#[derive(Default)]
pub struct Debounce {
    last: [Option<Instant>; 4],
}

impl Debounce {
    /// True if this push counts.
    pub fn accept(&mut self, button: Button, at: Instant) -> bool {
        let slot = &mut self.last[button as usize];
        let ok = slot.is_none_or(|t| at.saturating_duration_since(t) >= REPEAT);
        if ok {
            *slot = Some(at);
        }
        ok
    }
}

/// Start a thread that calls `on_push` for each push. Returns an error if
/// the GPIO lines are not available, for example on a desktop computer.
#[cfg(target_os = "linux")]
pub fn spawn(
    chip: &str,
    pins: ButtonPins,
    on_push: impl Fn(Button) + Send + 'static,
) -> Result<(), crate::PanelError> {
    use gpiocdev::Request;
    use gpiocdev::line::{Bias, EdgeDetection, EdgeKind};

    let offsets: Vec<u32> = Button::ALL.iter().map(|b| b.pin(&pins)).collect();
    let req = Request::builder()
        .on_chip(chip)
        .with_consumer("gatefold-buttons")
        .with_lines(&offsets)
        .as_input()
        .as_active_low()
        .with_bias(Bias::PullUp)
        .with_edge_detection(EdgeDetection::RisingEdge)
        .with_debounce_period(Duration::from_millis(30))
        .request()
        .map_err(|e| crate::PanelError::Gpio(e.to_string()))?;
    std::thread::Builder::new()
        .name("buttons".into())
        .spawn(move || {
            let mut debounce = Debounce::default();
            loop {
                match req.read_edge_event() {
                    Ok(e) if e.kind == EdgeKind::Rising => {
                        let Some(button) =
                            Button::ALL.into_iter().find(|b| b.pin(&pins) == e.offset)
                        else {
                            continue;
                        };
                        if debounce.accept(button, Instant::now()) {
                            on_push(button);
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!("buttons: cannot read the GPIO lines: {e}");
                        std::thread::sleep(Duration::from_secs(5));
                    }
                }
            }
        })
        .map_err(|e| crate::PanelError::Gpio(e.to_string()))?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn spawn(
    _chip: &str,
    _pins: ButtonPins,
    _on_push: impl Fn(Button) + Send + 'static,
) -> Result<(), crate::PanelError> {
    Err(crate::PanelError::Gpio("no GPIO on this system".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bounce_counts_once() {
        let t = Instant::now();
        let mut d = Debounce::default();
        assert!(d.accept(Button::A, t));
        assert!(!d.accept(Button::A, t + Duration::from_millis(100)));
        assert!(d.accept(Button::B, t + Duration::from_millis(100)));
        assert!(d.accept(Button::A, t + REPEAT));
        assert_eq!(Button::parse("c"), Some(Button::C));
        assert_eq!(Button::parse("e"), None);
    }
}

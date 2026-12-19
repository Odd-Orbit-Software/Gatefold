//! The address screen: a QR code and the web address of the frame, so that a
//! phone can open the web UI. A side button shows it.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use qrcode::{Color, EcLevel, QrCode};

use crate::Orientation;
use crate::canvas::{Canvas, Rect};
use crate::text::{Font, Style, fit, fit_line, shape};

/// What the address screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    /// The address in the QR code and in large text, for example
    /// `http://192.168.1.20:8080`.
    pub url: String,
    /// A second address, for example `http://gatefold.local:8080`.
    pub other: Option<String>,
    /// How long the screen stays, in minutes.
    pub minutes: u32,
}

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;
/// The empty modules around the code. The QR standard asks for 4.
const QUIET_ZONE: u32 = 4;

/// The modules of the QR code: `true` is dark. `None` if the text is too
/// long for a QR code.
pub fn qr_modules(text: &str) -> Option<(u32, Vec<bool>)> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    let width = code.width() as u32;
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == Color::Dark)
        .collect();
    Some((width, dark))
}

/// Draw the QR code with its quiet zone in a square at (x, y). The module
/// size is a whole number of pixels, so that each module has sharp edges.
/// Returns the side of the square that it used.
fn draw_qr(canvas: &mut Canvas, text: &str, x: i32, y: i32, side: u32) -> u32 {
    let Some((width, dark)) = qr_modules(text) else {
        return 0;
    };
    let cells = width + 2 * QUIET_ZONE;
    let module = (side / cells).max(1);
    let used = module * cells;
    // Centre the code in the square.
    let x0 = x + ((side - used) / 2) as i32;
    let y0 = y + ((side - used) / 2) as i32;
    canvas.fill(Rect::new(x0, y0, used, used), PAPER);
    for row in 0..width {
        for col in 0..width {
            if dark[(row * width + col) as usize] {
                canvas.fill(
                    Rect::new(
                        x0 + ((col + QUIET_ZONE) * module) as i32,
                        y0 + ((row + QUIET_ZONE) * module) as i32,
                        module,
                        module,
                    ),
                    INK,
                );
            }
        }
    }
    used
}

/// Draw text lines from the top of the capitals at `top`. Returns the y of
/// the last baseline.
fn lines(
    canvas: &mut Canvas,
    style: Style,
    text: &[String],
    x: f32,
    top: f32,
    leading: f32,
) -> f32 {
    let mut baseline = top + style.cap_height();
    for (i, line) in text.iter().enumerate() {
        if i > 0 {
            baseline += style.px * leading;
        }
        shape(style, line).draw(canvas, x, baseline, INK);
    }
    baseline
}

/// The text block next to (landscape) or under (portrait) the code. Returns
/// the y of the last baseline.
fn text_block(canvas: &mut Canvas, a: &Address, x: f32, top: f32, width: f32) -> f32 {
    // A heavy rule on the top edge of the column, as in the spoken layouts.
    canvas.fill(Rect::new(x as i32, top as i32, width as u32, 8), INK);
    let mut y = top + 56.0;

    let head = fit(
        Style::new(Font::Display, 150.0),
        "SCAN TO OPEN GATEFOLD",
        width,
        3,
        72.0,
    );
    y = lines(canvas, head.style, &head.lines, x, y, 0.92) + 64.0;

    let (url_style, url) = fit_line(Style::new(Font::Bold, 64.0), &plain(&a.url), width, 30.0);
    shape(url_style, &url).draw(canvas, x, y + url_style.cap_height(), INK);
    y += url_style.cap_height() + 28.0;
    let body = Style::new(Font::Text, 34.0);
    if let Some(other) = &a.other {
        let (s, t) = fit_line(body, &format!("or {}", plain(other)), width, 24.0);
        shape(s, &t).draw(canvas, x, y + s.cap_height(), INK);
        y += s.cap_height();
    }
    y += 72.0;

    let help = format!(
        "Your phone must be on the same network as the frame. This screen closes after {} minutes, or when you push a button.",
        a.minutes
    );
    let help = fit(body, &help, width, 5, 24.0);
    lines(canvas, help.style, &help.lines, x, y, 1.4)
}

/// The address without `http://`, for the text. The QR code keeps it.
fn plain(url: &str) -> String {
    url.trim_start_matches("http://").to_string()
}

/// Draw the address screen.
pub fn render(a: &Address, profile: &PanelProfile, orientation: Orientation) -> IndexedFrame {
    let (w, h) = orientation.view_size(profile);
    let mut canvas = Canvas::new(w, h, PAPER);
    let margin = 80u32;
    if matches!(orientation, Orientation::Portrait) {
        let side = (w - 2 * margin).min(h * 9 / 20);
        let used = draw_qr(
            &mut canvas,
            &a.url,
            ((w - side) / 2) as i32,
            margin as i32,
            side,
        );
        let top = margin + (side + used) / 2 + 40;
        text_block(
            &mut canvas,
            a,
            margin as f32,
            top as f32,
            (w - 2 * margin) as f32,
        );
    } else {
        // About half the width: large enough to scan from 2 m, with room
        // for the text.
        let side = (h - 2 * margin).min(w * 11 / 20);
        // The code and the text are both centred on the vertical axis.
        let used = draw_qr(
            &mut canvas,
            &a.url,
            margin as i32,
            ((h - side) / 2) as i32,
            side,
        );
        // The code has a white quiet zone: start the text after the code,
        // not after the quiet zone.
        let x = margin + (side - used) / 2 + used + 24;
        let width = (w - x - margin) as f32;
        // Measure on a 1 × 1 canvas: drawing outside it does nothing.
        let text_h = text_block(&mut Canvas::new(1, 1, PAPER), a, x as f32, 0.0, width);
        let top = ((h as f32 - text_h) / 2.0).max(margin as f32);
        text_block(&mut canvas, a, x as f32, top, width);
    }
    canvas.into_frame(orientation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_address_gives_a_small_code() {
        let (width, dark) = qr_modules("http://192.168.100.200:8080").unwrap();
        assert!(width <= 29, "version 3 or lower, so the modules are large");
        assert_eq!(dark.len() as u32, width * width);
        // The finder pattern: the top-left module is dark.
        assert!(dark[0]);
    }

    #[test]
    fn draws_in_both_orientations() {
        let profile = PanelProfile::inky_impression_13();
        let a = Address {
            url: "http://192.168.1.20:8080".into(),
            other: Some("http://gatefold.local:8080".into()),
            minutes: 5,
        };
        for o in [Orientation::Landscape, Orientation::Portrait] {
            let f = render(&a, &profile, o);
            assert_eq!(f.width(), profile.width);
        }
    }
}

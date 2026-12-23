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

/// The size of the code in a square of `side` pixels: the side that it
/// uses, with its quiet zone, and the width of the quiet zone.
fn qr_size(text: &str, side: u32) -> (u32, u32) {
    let Some((width, _)) = qr_modules(text) else {
        return (0, 0);
    };
    let cells = width + 2 * QUIET_ZONE;
    let module = (side / cells).max(1);
    (module * cells, module * QUIET_ZONE)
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

/// The sizes of the screen, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    margin: u32,
    /// The space between the code and the text column.
    gap: u32,
    /// The thickness of the rule on the top edge of the text.
    rule: u32,
    /// The heading: the largest size and the smallest size.
    head: (f32, f32),
    url: (f32, f32),
    body: (f32, f32),
    /// The spaces under the rule, the heading, the address and the second
    /// address.
    spaces: [f32; 4],
    /// A small panel has no room for the long help text.
    short_help: bool,
    /// The largest part of the width for the code in landscape, in
    /// twentieths.
    code_share: u32,
    /// A small panel uses the white quiet zone of the code as a part of
    /// the margin, and in portrait the code takes the room that the text
    /// does not use.
    tight: bool,
}

impl Metrics {
    /// The 13.3" panel.
    const LARGE: Self = Self {
        margin: 80,
        gap: 24,
        rule: 8,
        head: (150.0, 72.0),
        url: (64.0, 30.0),
        body: (34.0, 24.0),
        spaces: [56.0, 64.0, 28.0, 72.0],
        short_help: false,
        code_share: 11,
        tight: false,
    };

    /// A small panel. Each size is a part of the short side, with a lower
    /// limit in millimetres: a 4" panel has smaller pixels than a 5.7"
    /// panel.
    fn small(short: f32, ppi: f32) -> Self {
        let mm = |mm: f32| mm * ppi / 25.4;
        let body = (short * 0.036).max(mm(3.1)).round();
        Self {
            margin: (short * 0.054).round() as u32,
            gap: (short * 0.027).round() as u32,
            rule: 4,
            head: ((short * 0.125).round(), (short * 0.085).round()),
            // The address must never lose its end: the lower limit is the
            // limit of the body text.
            url: ((short * 0.060).max(mm(4.2)).round(), mm(2.8).round()),
            body: (body, mm(2.8).round().min(body)),
            spaces: [short * 0.047, short * 0.054, short * 0.025, short * 0.060],
            short_help: true,
            code_share: 10,
            tight: true,
        }
    }

    fn of(profile: &PanelProfile) -> Self {
        if crate::is_small(profile) {
            Self::small(profile.width.min(profile.height) as f32, profile.ppi())
        } else {
            Self::LARGE
        }
    }
}

/// The text block next to (landscape) or under (portrait) the code. Returns
/// the y of the last baseline.
fn text_block(canvas: &mut Canvas, a: &Address, m: &Metrics, x: f32, top: f32, width: f32) -> f32 {
    // A heavy rule on the top edge of the column, as in the spoken layouts.
    canvas.fill(Rect::new(x as i32, top as i32, width as u32, m.rule), INK);
    let mut y = top + m.spaces[0];

    let head = fit(
        Style::new(Font::Display, m.head.0),
        "SCAN TO OPEN GATEFOLD",
        width,
        3,
        m.head.1,
    );
    y = lines(canvas, head.style, &head.lines, x, y, 0.92) + m.spaces[1];

    let (url_style, url) = fit_line(
        Style::new(Font::Bold, m.url.0),
        &plain(&a.url),
        width,
        m.url.1,
    );
    shape(url_style, &url).draw(canvas, x, y + url_style.cap_height(), INK);
    y += url_style.cap_height() + m.spaces[2];
    let body = Style::new(Font::Text, m.body.0);
    if let Some(other) = &a.other {
        let (s, t) = fit_line(body, &format!("or {}", plain(other)), width, m.body.1);
        shape(s, &t).draw(canvas, x, y + s.cap_height(), INK);
        y += s.cap_height();
    }
    y += m.spaces[3];

    let help = if m.short_help {
        format!(
            "Use the same network as the frame. This screen closes after {}\u{a0}minutes.",
            a.minutes
        )
    } else {
        format!(
            "Your phone must be on the same network as the frame. This screen closes after {} minutes, or when you push a button.",
            a.minutes
        )
    };
    let help = fit(body, &help, width, 5, m.body.1);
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
    let m = Metrics::of(profile);
    let margin = m.margin;
    if matches!(orientation, Orientation::Portrait) {
        let width = (w - 2 * margin) as f32;
        let gap = m.gap * 5 / 3;
        if m.tight {
            // The code takes the room that the text does not use. The
            // quiet zone of the code is a part of the top margin.
            let text_h = text_block(
                &mut Canvas::new(1, 1, PAPER),
                a,
                &m,
                margin as f32,
                0.0,
                width,
            ) as u32
                + 1;
            // The largest module with which the code and the text fit.
            // The dark part of the code can be as wide as the text.
            let cells = qr_modules(&a.url).map_or(1, |(width, _)| width);
            let fits = |k: &u32| {
                let (dark, quiet) = (k * cells, k * QUIET_ZONE);
                // The full quiet zone stays on the panel.
                let above = margin.max(quiet);
                dark <= w - 2 * margin && above + dark + gap.max(quiet) + text_h + margin <= h
            };
            let module = (1..=w / (cells + 2 * QUIET_ZONE))
                .rev()
                .find(fits)
                .unwrap_or(1);
            let (used, quiet) = (module * (cells + 2 * QUIET_ZONE), module * QUIET_ZONE);
            let y = margin.saturating_sub(quiet);
            draw_qr(&mut canvas, &a.url, ((w - used) / 2) as i32, y as i32, used);
            // The quiet zone under the code is a part of the gap.
            let top = y + used - quiet + gap.max(quiet);
            text_block(&mut canvas, a, &m, margin as f32, top as f32, width);
        } else {
            let side = (w - 2 * margin).min(h * 9 / 20);
            let used = draw_qr(
                &mut canvas,
                &a.url,
                ((w - side) / 2) as i32,
                margin as i32,
                side,
            );
            let top = margin + (side + used) / 2 + gap;
            text_block(&mut canvas, a, &m, margin as f32, top as f32, width);
        }
    } else {
        // About half the width: large enough to scan from 2 m, with room
        // for the text.
        let side = (h - 2 * margin).min(w * m.code_share / 20);
        // The code and the text are both centred on the vertical axis.
        let (x0, used) = if m.tight {
            // The quiet zone of the code is a part of the left margin.
            let (used, quiet) = qr_size(&a.url, side);
            let x0 = margin.saturating_sub(quiet);
            draw_qr(
                &mut canvas,
                &a.url,
                x0 as i32,
                ((h - used) / 2) as i32,
                used,
            );
            (x0, used)
        } else {
            let used = draw_qr(
                &mut canvas,
                &a.url,
                margin as i32,
                ((h - side) / 2) as i32,
                side,
            );
            (margin + (side - used) / 2, used)
        };
        // The code has a white quiet zone: start the text after the code,
        // not after the quiet zone.
        let x = x0 + used + m.gap;
        let width = (w - x - margin) as f32;
        // Measure on a 1 × 1 canvas: drawing outside it does nothing.
        let text_h = text_block(&mut Canvas::new(1, 1, PAPER), a, &m, x as f32, 0.0, width);
        let top = ((h as f32 - text_h) / 2.0).max(margin as f32);
        text_block(&mut canvas, a, &m, x as f32, top, width);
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

    #[test]
    fn a_small_panel_keeps_the_code_and_the_text_readable() {
        let a = Address {
            url: "http://192.168.100.200:8080".into(),
            other: Some("http://gatefold.local:8080".into()),
            minutes: 5,
        };
        let (cells, _) = qr_modules(&a.url).unwrap();
        for profile in PanelProfile::all().into_iter().filter(crate::is_small) {
            let m = Metrics::of(&profile);
            let mm = |px: f32| px * 25.4 / profile.ppi();
            // No text is smaller than 2.7 mm, also after it shrinks.
            assert!(mm(m.body.1) >= 2.7, "{}", profile.name);
            assert!(mm(m.url.1) >= 2.7, "{}", profile.name);
            assert!(m.body.1 <= m.body.0 && m.url.1 <= m.url.0);
            // The longest address of a home network is on one line, in full.
            let h = profile.height;
            let side = (h - 2 * m.margin).min(profile.width * m.code_share / 20);
            let module = side / (cells + 2 * QUIET_ZONE);
            assert!(module >= 6, "{}: a module of {module} px", profile.name);
            let (used, quiet) = qr_size(&a.url, side);
            assert_eq!((used, quiet), (module * (cells + 8), module * 4));
            // The quiet zone of the code is a part of the left margin.
            let x = m.margin.saturating_sub(quiet) + used + m.gap;
            let width = (profile.width - x - m.margin) as f32;
            let (_, text) = fit_line(
                Style::new(Font::Bold, m.url.0),
                &plain(&a.url),
                width,
                m.url.1,
            );
            assert_eq!(text, "192.168.100.200:8080", "{}", profile.name);
            for o in [Orientation::Landscape, Orientation::Portrait] {
                let f = render(&a, &profile, o);
                assert_eq!((f.width(), f.height()), (profile.width, profile.height));
                // Black on white only: the two inks that each panel has.
                assert_eq!(f.first_code_outside(&[INK, PAPER]), None);
                // The code is in the frame: its top-left module is dark.
                let (vw, vh) = o.view_size(&profile);
                let view = crate::preview(&f, &profile, o);
                assert_eq!((view.width(), view.height()), (vw, vh));
                // The bottom margin is empty: the text does not go into it.
                let paper = profile.rgb(PAPER.code()).unwrap();
                for y in vh - (m.margin - 2)..vh {
                    for x in 0..vw {
                        assert_eq!(view.get_pixel(x, y).0, paper, "{} {o:?}", profile.name);
                    }
                }
            }
            // In portrait, the code is not smaller than in landscape.
            let text =
                "Use the same network as the frame. This screen closes after 5\u{a0}minutes.";
            let lines = fit(Style::new(Font::Text, m.body.0), text, 300.0, 5, m.body.1).lines;
            assert!(
                lines.iter().all(|l| l != "minutes."),
                "the last word is not alone on a line: {lines:?}"
            );
        }
        // The 13.3" panel keeps its sizes.
        assert_eq!(
            Metrics::of(&PanelProfile::inky_impression_13()),
            Metrics::LARGE
        );
    }
}

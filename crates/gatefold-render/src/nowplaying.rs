//! Now-playing layouts for music (plan §5.6).
//!
//! Each layout is a function that draws a [`Scene`] on a [`Canvas`] in
//! view coordinates, for landscape and for portrait. The rules:
//!
//! - The panel never shows an account name. It shows only the service name.
//! - The layouts use no grey: black, white and solid fields of one ink. Only
//!   the cover (and the blur of Standard) go through the ditherer.
//! - The cover, the text slots and the shapes stay in the same place from
//!   track to track.
//! - States are words: PAUSED, NEXT.
//! - Text is solid pixels, drawn after dithering.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage};

use crate::canvas::{Canvas, Rect};
use crate::ink::{self, text_on};
use crate::text::{self, Fitted, Font, Style, caps, fit, fit_box, fit_line, shape};
use crate::{Dither, Fit, Orientation, fit as fit_image, tone};

/// One track, as the layouts show it.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub now: Track,
    pub next: Option<Track>,
    /// The item after `next`, where the service tells it.
    pub then: Option<Track>,
    /// The cover, decoded. `None`: the layout draws a plain record.
    pub art: Option<RgbImage>,
    /// The service name, for example "Spotify". Never an account name.
    pub service: String,
    pub paused: bool,
    pub media: Media,
}

/// What plays. Music is the usual case. Standard and Riso Print also show
/// the other kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Media {
    #[default]
    Music,
    /// An audiobook or a podcast. With no cover, the layout shows the
    /// title on a plain card, not a record.
    Spoken,
    /// A film or a TV episode. The state is NOW WATCHING.
    Video,
}

/// How the cover goes through the ditherer: the same choice as for photos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtTone {
    pub method: Dither,
    /// Shadow lift before dithering (see [`tone::lift_shadows`]).
    pub lift: f32,
}

impl Default for ArtTone {
    fn default() -> Self {
        Self {
            method: Dither::Pimoroni,
            lift: 0.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    TourBill,
    CentreLabel,
    RisoPrint,
    Standard,
    Cassette,
    Mixtape,
    TapeDeck,
}

impl Layout {
    pub const ALL: [Layout; 7] = [
        Self::TourBill,
        Self::CentreLabel,
        Self::RisoPrint,
        Self::Standard,
        Self::Cassette,
        Self::Mixtape,
        Self::TapeDeck,
    ];

    /// The layouts that a small panel has (see [`crate::is_small`]): all
    /// of them, each in an arrangement for the size.
    pub const SMALL: [Layout; 7] = Self::ALL;

    /// The layouts that this panel has.
    pub fn for_panel(profile: &PanelProfile) -> &'static [Layout] {
        if crate::is_small(profile) {
            &Self::SMALL
        } else {
            &Self::ALL
        }
    }

    /// The layout that this panel shows for this layout. A panel shows
    /// Standard for a layout that it does not have.
    pub fn on(self, profile: &PanelProfile) -> Layout {
        if Self::for_panel(profile).contains(&self) {
            self
        } else {
            Self::Standard
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::TourBill => "tour-bill",
            Self::CentreLabel => "centre-label",
            Self::RisoPrint => "riso-print",
            Self::Standard => "standard",
            Self::Cassette => "cassette",
            Self::Mixtape => "mixtape",
            Self::TapeDeck => "tape-deck",
        }
    }
}

/// Draw the scene and return the frame in panel coordinates.
pub fn render(
    scene: &Scene,
    layout: Layout,
    profile: &PanelProfile,
    orientation: Orientation,
    tone: ArtTone,
) -> IndexedFrame {
    let (w, h) = orientation.view_size(profile);
    let mut d = Draw {
        canvas: Canvas::new(w, h, Colour::White),
        profile,
        tone,
        portrait: matches!(orientation, Orientation::Portrait),
    };
    if crate::is_small(profile) {
        // The small layouts have the spirit of the 13.3" layouts, but
        // they are not copies at a smaller scale.
        match layout.on(profile) {
            Layout::TourBill => crate::small_music::tour_bill(&mut d, scene),
            Layout::CentreLabel => crate::small_music::centre_label(&mut d, scene),
            Layout::RisoPrint => crate::small_music::riso_print(&mut d, scene),
            Layout::Cassette => crate::small_tapes::cassette_case(&mut d, scene),
            Layout::Mixtape => crate::small_tapes::mixtape(&mut d, scene),
            Layout::TapeDeck => crate::small_tapes::tape_deck(&mut d, scene),
            Layout::Standard => crate::small::standard(&mut d, scene),
        }
        return d.canvas.into_frame(orientation);
    }
    match layout {
        Layout::TourBill => tour_bill(&mut d, scene),
        Layout::CentreLabel => centre_label(&mut d, scene),
        Layout::RisoPrint => riso_print(&mut d, scene),
        Layout::Standard => standard(&mut d, scene),
        Layout::Cassette => crate::cassette::cassette_case(&mut d, scene),
        Layout::Mixtape => crate::cassette::mixtape(&mut d, scene),
        Layout::TapeDeck => crate::cassette::tape_deck(&mut d, scene),
    }
    d.canvas.into_frame(orientation)
}

pub(crate) struct Draw<'a> {
    pub(crate) canvas: Canvas,
    pub(crate) profile: &'a PanelProfile,
    pub(crate) tone: ArtTone,
    pub(crate) portrait: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Align {
    Left,
    Centre,
    Right,
}

// The drawing helpers take a position, a size, an alignment and a colour.
#[allow(clippy::too_many_arguments)]
impl Draw<'_> {
    pub(crate) fn w(&self) -> i32 {
        self.canvas.width() as i32
    }

    pub(crate) fn h(&self) -> i32 {
        self.canvas.height() as i32
    }

    /// A real length on this panel, in pixels.
    pub(crate) fn mm(&self, mm: f32) -> f32 {
        mm * self.profile.ppi() / 25.4
    }

    /// The cover in `r`, cropped to fill it. Without art, a plain record.
    pub(crate) fn cover(&mut self, scene: &Scene, r: Rect, empty_ink: Colour) {
        if scene.media == Media::Music {
            self.art(scene.art.as_ref(), r, empty_ink);
        } else {
            // A record would say "music".
            self.art_or_title(scene.art.as_ref(), r, empty_ink, &scene.now.title);
        }
    }

    /// The art in `r`, cropped to fill it. Without art, a plain record.
    pub(crate) fn art(&mut self, art: Option<&RgbImage>, r: Rect, empty_ink: Colour) {
        match art {
            Some(art) => {
                let mut img = fit_image(art, r.w, r.h, Fit::COVER_CENTRE);
                tone::lift_shadows(&mut img, self.tone.lift);
                self.canvas
                    .image(&img, r.x, r.y, self.profile, self.tone.method, None);
            }
            None => self.no_art(r, empty_ink),
        }
    }

    /// The art, or for an item with no art a typeset cover: `title` in
    /// display capitals on a field of `ink`. For books, episodes and films,
    /// where a record would say "music".
    pub(crate) fn art_or_title(
        &mut self,
        art: Option<&RgbImage>,
        r: Rect,
        ink: Colour,
        title: &str,
    ) {
        if art.is_some() {
            return self.art(art, r, ink);
        }
        self.canvas.fill(r, ink);
        // A small field (on a small panel) has a smaller inset and smaller
        // letters.
        let side = r.w.min(r.h) as i32;
        let inset = (side / 12).clamp(30, 60).min(side / 9);
        let w = r.w as i32 - 2 * inset;
        let h = r.h as f32 * 0.7;
        let max = (side as f32 * 0.24).min(200.0);
        let min = (side as f32 * 0.13).min(40.0);
        let f = fit_box(
            Style::new(Font::Display, max).tracked(0.005),
            &caps(title),
            w as f32,
            h,
            3,
            0.9,
            min,
        );
        let fg = crate::ink::text_on(ink);
        self.lines_up(
            &f,
            r.x + inset,
            w,
            (r.bottom() - inset) as f32,
            0.9,
            Align::Left,
            fg,
        );
    }

    /// A record on a field of `ink`, for an item that has no art.
    pub(crate) fn no_art(&mut self, r: Rect, ink: Colour) {
        self.canvas.fill(r, ink);
        let cx = r.x as f32 + r.w as f32 / 2.0;
        let cy = r.y as f32 + r.h as f32 / 2.0;
        let rad = r.w.min(r.h) as f32 * 0.36;
        let label = if ink == Colour::Black {
            Colour::White
        } else {
            Colour::Black
        };
        self.canvas.disc(cx, cy, rad, label);
        self.canvas.disc(cx, cy, rad * 0.36, ink);
        self.canvas.disc(cx, cy, rad * 0.06, label);
    }

    /// Draw fitted lines. The top of the capitals of the first line is at
    /// `top`. Returns the baseline of the last line.
    pub(crate) fn lines(
        &mut self,
        f: &Fitted,
        x: i32,
        w: i32,
        top: f32,
        leading: f32,
        a: Align,
        c: Colour,
    ) -> f32 {
        let cap = f.style.cap_height();
        let step = f.style.px * leading;
        let mut base = top + cap;
        for (i, line) in f.lines.iter().enumerate() {
            if i > 0 {
                base += step;
            }
            self.line(f.style, line, x, w, base, a, c);
        }
        base
    }

    /// Draw fitted lines so that the baseline of the last line is at `base`.
    /// Returns the top of the capitals of the first line.
    pub(crate) fn lines_up(
        &mut self,
        f: &Fitted,
        x: i32,
        w: i32,
        base: f32,
        leading: f32,
        a: Align,
        c: Colour,
    ) -> f32 {
        let step = f.style.px * leading;
        let n = f.lines.len().max(1) as f32;
        let first = base - step * (n - 1.0);
        let top = first - f.style.cap_height();
        self.lines(f, x, w, top, leading, a, c);
        top
    }

    pub(crate) fn line(
        &mut self,
        s: Style,
        text: &str,
        x: i32,
        w: i32,
        base: f32,
        a: Align,
        c: Colour,
    ) {
        let run = shape(s, text);
        let left = match a {
            Align::Left => x as f32,
            Align::Centre => x as f32 + (w as f32 - run.width) / 2.0,
            Align::Right => (x + w) as f32 - run.width,
        };
        #[cfg(test)]
        DRAWN.with(|l| {
            l.borrow_mut().push(Drawn {
                text: text.to_string(),
                px: s.px,
                left,
                top: base - s.cap_height(),
                width: run.width,
                base,
            })
        });
        run.draw(&mut self.canvas, left, base, c);
    }

    /// A drawing that no text can be on: the cover, a tape, a key. The
    /// tests make sure that no line of text is on it.
    pub(crate) fn keep(&mut self, r: Rect) {
        #[cfg(test)]
        KEPT.with(|l| l.borrow_mut().push(r));
        let _ = r;
    }
}

/// One line of text that a layout drew, for the tests.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    pub text: String,
    pub px: f32,
    pub left: f32,
    /// The top of the capitals.
    pub top: f32,
    pub width: f32,
    pub base: f32,
}

#[cfg(test)]
thread_local! {
    /// The lines that `Draw::line` drew in this thread.
    pub(crate) static DRAWN: std::cell::RefCell<Vec<Drawn>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// The boxes that `Draw::keep` got in this thread.
    pub(crate) static KEPT: std::cell::RefCell<Vec<Rect>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The ink of the cover, or `fallback` for a cover with no strong colour.
pub(crate) fn cover_ink(scene: &Scene, fallback: Colour) -> Colour {
    scene
        .art
        .as_ref()
        .and_then(ink::main_ink)
        .unwrap_or(fallback)
}

/// The place of the cover in a square `slot`, with the shape of the art:
/// a poster or a book keeps the height and is narrower, and a wide picture
/// keeps the width and is lower. `centre` puts a narrow cover in the
/// middle of the slot. If not, it is at the left.
pub(crate) fn cover_in(scene: &Scene, slot: Rect, centre: bool) -> Rect {
    let shape = scene
        .art
        .as_ref()
        .map_or(1.0, |a| a.width() as f32 / a.height() as f32)
        .clamp(0.6, 1.78);
    if shape < 0.95 {
        let w = (slot.w as f32 * shape) as u32;
        let x = slot.x + if centre { (slot.w - w) as i32 / 2 } else { 0 };
        Rect::new(x, slot.y, w, slot.h)
    } else if shape > 1.05 {
        let h = (slot.h as f32 / shape) as u32;
        Rect::new(slot.x, slot.y + (slot.h - h) as i32 / 2, slot.w, h)
    } else {
        slot
    }
}

fn next_line(t: &Track) -> String {
    match &t.artist {
        Some(a) => format!("{} — {a}", t.title),
        None => t.title.clone(),
    }
}

// ----------------------------------------------------------------- Tour Bill

/// A screenprinted gig poster. The ground is one solid ink from the cover.
/// The title is in very large condensed capitals, the artist in a second
/// ink. The queue is a list of tour dates. A black band at the foot carries
/// the service, as the venue strip of a bill does.
fn tour_bill(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Black);
    let fg = text_on(ground);
    // The second ink for the artist, by colour theory on the six inks:
    // yellow is analogous to red, complementary to blue, next to green on
    // the wheel and the strongest light on black. On a yellow ground, red
    // is the warm neighbour. On white, red.
    let second = match ground {
        Colour::Red | Colour::Blue | Colour::Green | Colour::Black => Colour::Yellow,
        _ => Colour::Red,
    };
    let band_ink = if ground == Colour::Black {
        Colour::Yellow
    } else {
        Colour::Black
    };
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let m = 64;
    let title = caps(&scene.now.title);
    let artist = scene.now.artist.clone().unwrap_or_default();
    let venue = if scene.paused {
        format!("{} · PAUSED", caps(&scene.service))
    } else {
        caps(&scene.service)
    };

    // The rows: FROM the album, then NEXT and THEN by title. The slots
    // are constant, so the layout does not move when the queue is short.
    let mut rows: Vec<(&str, String)> = Vec::new();
    if let Some(a) = scene.now.album.clone().filter(|a| !a.trim().is_empty()) {
        rows.push(("FROM", a));
    }
    if let Some(n) = &scene.next {
        rows.push(("NEXT", n.title.clone()));
        if let Some(t) = &scene.then {
            rows.push(("THEN", t.title.clone()));
        }
    }
    let label = Style::new(Font::Display, 44.0).tracked(0.04);
    let row = Style::new(Font::Bold, 36.0);

    let (x, w, rule_y, row_bases, band, venue_px, venue_base) = if d.portrait {
        let cover = Rect::new(180, 64, 840, 840);
        d.cover(scene, cover, Colour::Black);
        let full = d.w() - 2 * m;
        let tf = fit_box(
            Style::new(Font::Display, 170.0).tracked(0.005),
            &title,
            full as f32,
            186.0,
            2,
            0.9,
            60.0,
        );
        d.lines_up(&tf, m, full, 1130.0, 0.9, Align::Centre, fg);
        let (a_style, a_text) = fit_line(Style::new(Font::Bold, 52.0), &artist, full as f32, 34.0);
        d.line(a_style, &a_text, m, full, 1198.0, Align::Centre, second);
        (
            m,
            full,
            1228,
            [1296.0, 1358.0, 1420.0],
            Rect::new(0, 1504, d.w() as u32, 96),
            48.0,
            1569.0,
        )
    } else {
        // The cover fills the height above the band.
        let cover = Rect::new(m, m, 900, 900);
        d.cover(scene, cover, Colour::Black);
        let x = cover.right() + 56;
        let w = d.w() - m - x;
        let tf = fit_box(
            Style::new(Font::Display, 250.0).tracked(0.005),
            &title,
            w as f32,
            460.0,
            5,
            0.9,
            60.0,
        );
        let tb = d.lines(&tf, x, w, m as f32, 0.9, Align::Left, fg);
        let af = fit_box(
            Style::new(Font::Bold, 56.0),
            &artist,
            w as f32,
            120.0,
            2,
            1.1,
            34.0,
        );
        d.lines(&af, x, w, tb + 44.0, 1.1, Align::Left, second);
        (
            x,
            w,
            734,
            [810.0, 880.0, 950.0],
            Rect::new(0, 1090, d.w() as u32, 110),
            56.0,
            1165.0,
        )
    };

    // Tour dates.
    // The rule heads the rows. With no rows (album mode, or a track with
    // no album and no queue), there is nothing to head.
    if !rows.is_empty() {
        d.canvas.fill(Rect::new(x, rule_y, w as u32, 6), fg);
    }
    let label_w = 150;
    for (i, (l, t)) in rows.iter().enumerate() {
        let base = row_bases[i];
        d.line(label, l, x, label_w, base, Align::Left, fg);
        let (s, t) = fit_line(row, t, (w - label_w) as f32, 30.0);
        d.line(s, &t, x + label_w, w - label_w, base, Align::Left, fg);
    }

    // The venue band.
    d.canvas.fill(band, band_ink);
    let (vs, vt) = fit_line(
        Style::new(Font::Display, venue_px).tracked(0.04),
        &venue,
        (d.w() - 2 * m) as f32,
        40.0,
    );
    d.line(
        vs,
        &vt,
        m,
        d.w() - 2 * m,
        venue_base,
        Align::Left,
        text_on(band_ink),
    );
}

// -------------------------------------------------------------- Centre Label

/// A vinyl record: the lead-in rim, the grooves with two track gaps, the
/// plain dead wax, the label and the spindle hole. A
/// wedge of light goes across the grooves. `hole` is the ink that shows
/// through the spindle hole.
fn vinyl(d: &mut Draw, cx: f32, cy: f32, r: f32, label: Colour, hole: Colour) {
    let lr = r * 0.41;
    let (g0, g1) = (r * 0.5, r * 0.935);
    let pitch = 6.0;
    for y in (cy - r) as i32 - 1..=(cy + r) as i32 + 1 {
        for x in (cx - r) as i32 - 1..=(cx + r) as i32 + 1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let rr = (dx * dx + dy * dy).sqrt();
            if rr > r {
                continue;
            }
            // Degrees from the right, counter-clockwise.
            let a = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            let lit = (rr > lr + 12.0 && rr < r * 0.958)
                && ((36.5..52.0).contains(&a) || (221.0..229.0).contains(&a));
            // The gaps between the tracks have no groove.
            let gap = [0.66, 0.81]
                .iter()
                .any(|g: &f32| (rr - r * g).abs() < pitch * 1.3);
            let turn = (rr - g0).rem_euclid(pitch) < 1.0;
            // In the light, only each third groove shows.
            let third = (rr - g0).rem_euclid(pitch * 3.0) < 1.0;
            let groove = rr >= g0 && rr <= g1 && !gap && if lit { third } else { turn };
            let c = match (lit, groove) {
                (true, true) => Colour::Black,
                (true, false) => Colour::White,
                (false, true) => Colour::White,
                (false, false) => Colour::Black,
            };
            d.canvas.set(x, y, c);
        }
    }
    d.canvas.ring(cx, cy, r - 5.0, r, Colour::Black);
    d.canvas.disc(cx, cy, lr, label);
    d.canvas.disc(cx, cy, 17.0, Colour::Black);
    d.canvas.disc(cx, cy, 11.0, hole);
}

/// A record half out of its sleeve, with the title very large beside it.
/// The cover is on the sleeve. The label of the record is one ink from the
/// cover, with the title, the artist and the album.
fn centre_label(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Yellow);
    let fg = text_on(ground);
    let label_ink = scene
        .art
        .as_ref()
        .map(ink::inks)
        .unwrap_or_default()
        .into_iter()
        .find(|s| s.share >= ink::MIN_SHARE && s.ink != ground)
        .map(|s| s.ink)
        .unwrap_or(if ground == Colour::Red {
            Colour::Blue
        } else {
            Colour::Red
        });
    let on_label = if label_ink == Colour::Blue {
        Colour::White
    } else {
        Colour::Black
    };
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let display = |px: f32| Style::new(Font::Display, px).tracked(0.005);
    let right = d.w() - 57;

    // The state and the service on two labels at the top.
    let state = if scene.paused {
        "PAUSED"
    } else {
        "NOW PLAYING"
    };
    let pick = |want: Colour, other: Colour| if ground == want { other } else { want };
    let fill = pick(Colour::Red, Colour::White);
    let t = crate::broadcast::tag(d, state, 56, 61, Align::Left, Some(fill), text_on(fill));
    d.canvas.outline(t, 4, Colour::Black);
    let fill = pick(Colour::Green, Colour::White);
    let svc = caps(&scene.service);
    let t = crate::broadcast::tag(d, &svc, right, 61, Align::Right, Some(fill), text_on(fill));
    d.canvas.outline(t, 4, Colour::Black);

    let side = 740;
    let sleeve = if d.portrait {
        Rect::new(50, 170, side, side)
    } else {
        Rect::new(56, 215, side, side)
    };
    let (cx, cy, r) = (
        sleeve.right() as f32 + 17.0,
        sleeve.y as f32 + side as f32 / 2.0,
        345.0,
    );
    // The two rules go behind the record. They are there with no text too.
    let rule = 10;
    let (r1, b1, r2, b2) = if d.portrait {
        (1318, 1410.0, 1446, 1535.0)
    } else {
        (755, 853.0, 889, 993.0)
    };
    for ry in [r1, r2] {
        let x = if d.portrait { 56 } else { cx as i32 };
        d.canvas
            .fill(Rect::new(x, ry, (right - x) as u32, rule as u32), fg);
    }
    vinyl(d, cx, cy, r, label_ink, ground);

    // The label: the title above the spindle, the artist and the album
    // below it. The sleeve hides the left part.
    let lr = r * 0.41;
    let lw = (lr * 1.7) as i32;
    let lx = (cx - lw as f32 / 2.0) as i32;
    // The width of the label at the height `y`, less a margin: text that
    // fits it stays on the label and off the dead wax.
    let chord = |y: f32| 2.0 * (lr * lr - (y - cy).powi(2)).max(0.0).sqrt() - 44.0;
    // The top of the first of two title lines is the narrowest place.
    let title_style = display(38.0);
    let title_top = cy - 36.0 - title_style.px - title_style.cap_height();
    let tf = fit(
        title_style,
        &caps(&scene.now.title),
        chord(title_top),
        2,
        26.0,
    );
    d.lines_up(&tf, lx, lw, cy - 36.0, 1.0, Align::Centre, on_label);
    let side_style = display(26.0);
    let sx = cx as i32 + 30;
    d.line(
        side_style,
        "SIDE A",
        sx,
        110,
        cy - 3.0,
        Align::Left,
        on_label,
    );
    d.line(
        side_style,
        "33 RPM",
        sx,
        110,
        cy + 25.0,
        Align::Left,
        on_label,
    );
    let mut y = cy + 44.0;
    if let Some(a) = &scene.now.artist {
        let st = display(38.0);
        let (s, t) = fit_line(st, &caps(a), chord(y + st.cap_height()), 26.0);
        y += s.cap_height();
        d.line(s, &t, lx, lw, y, Align::Centre, on_label);
        y += 12.0;
    }
    if let Some(a) = &scene.now.album {
        let st = display(34.0);
        let (s, t) = fit_line(st, &caps(a), chord(y + st.cap_height()), 26.0);
        y += s.cap_height();
        d.line(s, &t, lx, lw, y, Align::Centre, on_label);
    }

    // The sleeve goes over the record: a card with the cover on it.
    d.canvas.fill(sleeve, ground);
    d.canvas.outline(sleeve, 5, Colour::Black);
    let m = 20;
    let art = Rect::new(
        sleeve.x + m,
        sleeve.y + m,
        sleeve.w - 2 * m as u32,
        sleeve.h - 2 * m as u32,
    );
    d.cover(scene, art, Colour::Black);
    d.canvas.outline(art, 5, Colour::Black);

    // The title, then the artist and the next track under two rules.
    let artist = scene.now.artist.as_ref().map(|a| caps(a));
    let next = scene
        .next
        .as_ref()
        .map(|n| format!("NEXT: {}", caps(&n.title)));
    // Where a line of text starts: clear of the record and of the sleeve.
    let clear = |y: i32| -> i32 {
        let dy = y as f32 + rule as f32 / 2.0 - cy;
        let disc = if dy.abs() < r {
            (cx + (r * r - dy * dy).sqrt()) as i32 + 18
        } else {
            0
        };
        let card = if y < sleeve.bottom() + 20 {
            sleeve.right() + 24
        } else {
            0
        };
        disc.max(card).max(56)
    };
    let (title_x, title_w, title_top, title_h, lines) = if d.portrait {
        (56, right - 56, 960, 330, 3)
    } else {
        let x = (cx + r) as i32 + 28;
        (x, right - x, 200, 520, 6)
    };
    // The capitals are made taller, as on a poster.
    let stretch = 1.4;
    let f = fit_box(
        display(196.0),
        &caps(&scene.now.title),
        title_w as f32,
        title_h as f32 / stretch,
        lines,
        0.9,
        56.0,
    );
    let gap = (f.style.px * 0.2) as i32;
    // The title is in the middle of its room. In landscape a short title
    // stays near the top, as in the mockup.
    let cap = (f.style.cap_height().ceil() * stretch) as i32;
    let n = f.lines.len().max(1) as i32;
    let spare = (title_h - n * cap - (n - 1) * gap).max(0);
    let title_top = title_top
        + if d.portrait {
            spare / 2
        } else {
            (spare / 2).min(16)
        };
    d.tall_block(
        &f,
        title_x,
        title_w,
        title_top,
        stretch,
        gap,
        Align::Right,
        fg,
    );
    for (base, text, px) in [(b1, &artist, 92.0), (b2, &next, 86.0)] {
        let Some(text) = text else {
            continue;
        };
        let tx = clear(base as i32 - 60).max(clear(base as i32));
        // A long line takes two lines, up from its baseline.
        let room = (r2 - r1 - rule - 34) as f32;
        let w = (right - tx) as f32;
        let (st, one) = fit_line(display(px), text, w, 44.0);
        if one == *text {
            d.line(st, &one, tx, right - tx, base, Align::Right, fg);
        } else {
            let f = fit_box(display(px), text, w, room, 2, 1.1, 34.0);
            d.lines_up(&f, tx, right - tx, base + 8.0, 1.1, Align::Right, fg);
        }
    }
}

// ---------------------------------------------------------------- Riso Print

/// Two spot inks on white, like a risograph print. A block in the second ink
/// sits behind the cover, a small distance out of register. The title is in
/// both inks, also out of register.
fn riso_print(d: &mut Draw, scene: &Scene) {
    let (main, second) = riso_inks(scene);
    riso_print_with(d, scene, main, second);
}

/// The two inks of a riso print, from the cover: the main ink for text and
/// the second ink for the frame.
pub(crate) fn riso_inks(scene: &Scene) -> (Colour, Colour) {
    let ranked: Vec<Colour> = scene
        .art
        .as_ref()
        .map(|a| {
            ink::inks(a)
                .into_iter()
                .filter(|s| s.share >= 0.01)
                .map(|s| s.ink)
                .collect()
        })
        .unwrap_or_default();
    // The main ink carries text, so it must be dark enough on white: not
    // yellow. The second ink can be any other ink.
    let main = ranked
        .iter()
        .copied()
        .find(|&c| c != Colour::Yellow)
        .unwrap_or(Colour::Red);
    let second = ranked
        .iter()
        .copied()
        .find(|&c| c != main)
        .unwrap_or(match main {
            Colour::Red => Colour::Blue,
            Colour::Blue => Colour::Yellow,
            Colour::Green => Colour::Yellow,
            _ => Colour::Yellow,
        });
    (main, second)
}

fn riso_print_with(d: &mut Draw, scene: &Scene, main: Colour, second: Colour) {
    let m = 72;
    let off = 22;
    let head = Style::new(Font::Bold, 30.0).tracked(0.14);
    let head_text = format!(
        "{} · {}",
        caps(&scene.service),
        if scene.paused {
            "PAUSED"
        } else if scene.media == Media::Video {
            "NOW WATCHING"
        } else {
            "NOW PLAYING"
        }
    );
    let title = caps(&scene.now.title);
    let label = Style::new(Font::Display, 46.0).tracked(0.04);
    let row = Style::new(Font::Bold, 36.0);

    let (cover, x, w, top, title_box, artist_base, album_base, next_base, artist_lines) =
        if d.portrait {
            let side = 880;
            let cover = cover_in(scene, Rect::new(m, m, side as u32, side as u32), false);
            let top = cover.bottom() + off + 64;
            let w = d.w() - 2 * m;
            (
                cover,
                m,
                w,
                top,
                (top + 60, 1336),
                1414.0,
                1466.0,
                (d.h() - m) as f32,
                1,
            )
        } else {
            let side = 820;
            let slot = Rect::new(m, (d.h() - side - off) / 2, side as u32, side as u32);
            let cover = cover_in(scene, slot, false);
            // The text keeps the top and the bottom of the square.
            let x = cover.right() + off + 60;
            let (cover_y, cover_bottom) = (slot.y, slot.bottom());
            let next_base = (cover_bottom + off) as f32;
            (
                cover,
                x,
                d.w() - m - x,
                cover_y,
                (cover_y + 68, cover_bottom - 230),
                next_base - 148.0,
                next_base - 78.0,
                next_base,
                2,
            )
        };
    d.cover(scene, cover, main);
    // A frame in the second ink, out of register with the plate.
    let frame_w = if second == Colour::Yellow { 14 } else { 10 };
    d.canvas.outline(cover.offset(-off, -off), frame_w, second);
    d.line(
        head,
        &head_text,
        x,
        w,
        top as f32 + head.cap_height(),
        Align::Left,
        Colour::Black,
    );
    let tf = fit_box(
        Style::new(Font::Display, if d.portrait { 160.0 } else { 220.0 }).tracked(0.01),
        &title,
        w as f32 - 10.0,
        (title_box.1 - title_box.0) as f32,
        if d.portrait { 2 } else { 4 },
        0.9,
        64.0,
    );
    two_ink_lines(d, &tf, x, w, title_box.0 as f32, main, second);
    if let Some(a) = &scene.now.artist {
        let af = fit_box(
            Style::new(Font::Bold, 54.0),
            a,
            w as f32,
            110.0,
            artist_lines,
            1.1,
            32.0,
        );
        d.lines_up(&af, x, w, artist_base, 1.1, Align::Left, Colour::Black);
    }
    if let Some(a) = &scene.now.album {
        let (s, t) = fit_line(Style::new(Font::Text, 36.0), a, w as f32, 28.0);
        d.line(s, &t, x, w, album_base, Align::Left, Colour::Black);
    }
    next_row(d, scene, x, w, next_base, label, row, main);
}

/// The title in two inks, one ink to a line: the main ink, then the
/// second ink, as two passes of a riso print. Yellow is too light for text
/// on white, and a title of one line stays in the main ink.
pub(crate) fn two_ink_lines(
    d: &mut Draw,
    f: &Fitted,
    x: i32,
    w: i32,
    top: f32,
    main: Colour,
    second: Colour,
) {
    if second == Colour::Yellow || f.lines.len() < 2 {
        d.lines(f, x, w, top, 0.9, Align::Left, main);
        return;
    }
    let step = f.style.px * 0.9;
    for (i, line) in f.lines.iter().enumerate() {
        let one = Fitted {
            style: f.style,
            lines: vec![line.clone()],
        };
        let ink = if i % 2 == 0 { main } else { second };
        d.lines(&one, x, w, top + step * i as f32, 0.9, Align::Left, ink);
    }
}

#[allow(clippy::too_many_arguments)]
fn next_row(
    d: &mut Draw,
    scene: &Scene,
    x: i32,
    w: i32,
    base: f32,
    label: Style,
    row: Style,
    ink: Colour,
) {
    let Some(n) = &scene.next else { return };
    let lw = (text::width(label, "NEXT") + 24.0) as i32;
    d.line(label, "NEXT", x, lw, base, Align::Left, ink);
    let (s, t) = fit_line(row, &next_line(n), (w - lw) as f32, 28.0);
    d.line(s, &t, x + lw, w - lw, base, Align::Left, Colour::Black);
}

// ------------------------------------------------------------------ Standard

/// The cover in the centre, on a dark blur of the cover, with the title and
/// the artist below.
fn standard(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w() as u32, d.h() as u32);
    match &scene.art {
        Some(art) => {
            let bg = dark_blur(art, w, h);
            d.canvas
                .image(&bg, 0, 0, d.profile, Dither::FloydSteinberg, None);
        }
        None => d.canvas.fill(Rect::new(0, 0, w, h), Colour::Black),
    }
    let (cover, title_top, mx) = if d.portrait {
        let side = 1040u32;
        (
            Rect::new((d.w() - side as i32) / 2, 96, side, side),
            96 + side as i32 + 72,
            80,
        )
    } else {
        let side = 820u32;
        (
            Rect::new((d.w() - side as i32) / 2, 72, side, side),
            72 + side as i32 + 66,
            96,
        )
    };
    let cover = cover_in(scene, cover, true);
    d.cover(scene, cover, Colour::Black);
    let tw = d.w() - 2 * mx;
    let title = fit_box(
        Style::new(Font::Bold, 70.0),
        &scene.now.title,
        tw as f32,
        if d.portrait { 150.0 } else { 70.0 },
        if d.portrait { 2 } else { 1 },
        1.08,
        40.0,
    );
    let mut y = d.lines(
        &title,
        mx,
        tw,
        title_top as f32,
        1.08,
        Align::Centre,
        Colour::White,
    );
    if let Some(a) = &scene.now.artist {
        let (s, t) = fit_line(Style::new(Font::Text, 46.0), a, tw as f32, 30.0);
        y += 24.0 + s.cap_height();
        d.line(s, &t, mx, tw, y, Align::Centre, Colour::White);
    }
    let small = Style::new(Font::Bold, 28.0).tracked(0.12);
    let base = (d.h() - 56) as f32;
    let left = if scene.paused {
        format!("PAUSED · {}", caps(&scene.service))
    } else {
        caps(&scene.service)
    };
    if d.portrait {
        // Portrait is narrow: the two parts are stacked and centred.
        let up = if scene.next.is_some() { 52.0 } else { 0.0 };
        let t = text::ellipsize(small, &left, tw as f32);
        d.line(small, &t, mx, tw, base - up, Align::Centre, Colour::White);
        if let Some(n) = &scene.next {
            let t = text::ellipsize(small, &format!("NEXT · {}", caps(&next_line(n))), tw as f32);
            d.line(small, &t, mx, tw, base, Align::Centre, Colour::White);
        }
        return;
    }
    d.line(small, &left, mx, tw, base, Align::Left, Colour::White);
    if let Some(n) = &scene.next {
        let lw = text::width(small, &left) + 60.0;
        let t = text::ellipsize(
            small,
            &format!("NEXT · {}", caps(&next_line(n))),
            tw as f32 - lw,
        );
        d.line(small, &t, mx, tw, base, Align::Right, Colour::White);
    }
}

/// The cover, very blurred, darker and with less colour. A blur keeps only
/// large areas of colour, and these dither well (plan §5.6).
fn dark_blur(art: &RgbImage, w: u32, h: u32) -> RgbImage {
    let filled = fit_image(art, 64, (64 * h / w).max(1), Fit::COVER_CENTRE);
    let tiny = imageops::resize(&filled, 6, (6 * h / w).max(1), FilterType::Triangle);
    let mut out = imageops::resize(&tiny, w, h, FilterType::CatmullRom);
    for (_, y, p) in out.enumerate_pixels_mut() {
        // Darker to the bottom, where the text is.
        let t = y as f32 / h as f32;
        let k = 0.8 - 0.45 * t * t;
        let [r, g, b] = p.0.map(|v| v as f32);
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        *p = Rgb([r, g, b].map(|v| ((l + (v - l) * 0.7) * k).clamp(0.0, 255.0) as u8));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(art: Option<RgbImage>) -> Scene {
        Scene {
            now: Track {
                title: "A Very Long Song Title That Needs Two Lines".into(),
                artist: Some("The Example Band".into()),
                album: Some("An Album".into()),
            },
            next: Some(Track {
                title: "Next One".into(),
                artist: Some("Someone".into()),
                album: None,
            }),
            then: Some(Track {
                title: "Then This".into(),
                artist: None,
                album: None,
            }),
            art,
            service: "Navidrome".into(),
            paused: false,
            media: Media::Music,
        }
    }

    #[test]
    fn every_layout_draws_in_both_orientations() {
        let profile = PanelProfile::inky_impression_13();
        let art = RgbImage::from_fn(300, 300, |x, y| Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        for layout in Layout::ALL {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                for a in [Some(art.clone()), None] {
                    let f = render(&scene(a), layout, &profile, o, ArtTone::default());
                    assert_eq!((f.width(), f.height()), (profile.width, profile.height));
                    let valid: Vec<u8> = profile.palette.iter().map(|e| e.colour.code()).collect();
                    assert!(
                        f.pixels().iter().all(|c| valid.contains(c)),
                        "{layout:?} {o:?}"
                    );
                }
            }
        }
    }
}

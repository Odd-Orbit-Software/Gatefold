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
}

impl Layout {
    pub const ALL: [Layout; 4] = [
        Self::TourBill,
        Self::CentreLabel,
        Self::RisoPrint,
        Self::Standard,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::TourBill => "tour-bill",
            Self::CentreLabel => "centre-label",
            Self::RisoPrint => "riso-print",
            Self::Standard => "standard",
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
    match layout {
        Layout::TourBill => tour_bill(&mut d, scene),
        Layout::CentreLabel => centre_label(&mut d, scene),
        Layout::RisoPrint => riso_print(&mut d, scene),
        Layout::Standard => standard(&mut d, scene),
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

    /// The cover in `r`, cropped to fill it. Without art, a plain record.
    pub(crate) fn cover(&mut self, scene: &Scene, r: Rect, empty_ink: Colour) {
        self.art(scene.art.as_ref(), r, empty_ink);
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
        let inset = (r.w.min(r.h) as i32 / 12).clamp(30, 60);
        let w = r.w as i32 - 2 * inset;
        let h = r.h as f32 * 0.7;
        let max = (r.w.min(r.h) as f32 * 0.24).min(200.0);
        let f = fit_box(
            Style::new(Font::Display, max).tracked(0.005),
            &caps(title),
            w as f32,
            h,
            3,
            0.9,
            40.0,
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
        run.draw(&mut self.canvas, left, base, c);
    }
}

/// The ink of the cover, or `fallback` for a cover with no strong colour.
pub(crate) fn cover_ink(scene: &Scene, fallback: Colour) -> Colour {
    scene
        .art
        .as_ref()
        .and_then(ink::main_ink)
        .unwrap_or(fallback)
}

fn next_line(t: &Track) -> String {
    match &t.artist {
        Some(a) => format!("{} — {a}", t.title),
        None => t.title.clone(),
    }
}

// ----------------------------------------------------------------- Tour Bill

/// A screenprinted gig poster. The ground is one solid ink from the cover.
/// The title is in very large condensed capitals. The queue is a list of
/// tour dates.
fn tour_bill(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Black);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let m = 64;
    let presents = Style::new(Font::Bold, 30.0).tracked(0.14);
    let head = format!(
        "{} {}",
        caps(&scene.service),
        if scene.paused {
            "· PAUSED"
        } else {
            "PRESENTS"
        }
    );
    let title = caps(&scene.now.title);
    let artist = scene.now.artist.clone().unwrap_or_default();
    // Three rows (NOW, NEXT, THEN) always have space, so the layout does
    // not move when the queue is shorter.
    let dates_top = d.h() - m - 214;
    let full = d.w() - 2 * m;

    if d.portrait {
        let side = 912;
        let cover = Rect::new((d.w() - side) / 2, 112, side as u32, side as u32);
        d.line(
            presents,
            &head,
            m,
            full,
            64.0 + presents.cap_height(),
            Align::Centre,
            fg,
        );
        d.cover(scene, cover, Colour::Black);
        // The artist sits above the dates. The title sits on the artist.
        let (a_style, a_text) = fit_line(Style::new(Font::Bold, 52.0), &artist, full as f32, 34.0);
        let artist_base = (dates_top - 30) as f32;
        d.line(a_style, &a_text, m, full, artist_base, Align::Centre, fg);
        let title_bottom = artist_base - a_style.cap_height() - 30.0;
        let title_top = (cover.bottom() + 40) as f32;
        let tf = fit_box(
            Style::new(Font::Display, 170.0).tracked(0.005),
            &title,
            full as f32,
            title_bottom - title_top,
            2,
            0.9,
            60.0,
        );
        d.lines_up(&tf, m, full, title_bottom, 0.9, Align::Centre, fg);
    } else {
        let side = 832;
        let cover = Rect::new(m, m, side as u32, side as u32);
        let x = m + side + 56;
        let w = d.w() - m - x;
        d.cover(scene, cover, Colour::Black);
        d.line(
            presents,
            &head,
            x,
            w,
            m as f32 + presents.cap_height(),
            Align::Left,
            fg,
        );
        // The artist sits on the bottom edge of the cover. The title fills
        // the box between the top line and the artist.
        let artist_base = (cover.bottom() - 6) as f32;
        let af = fit_box(
            Style::new(Font::Bold, 60.0),
            &artist,
            w as f32,
            140.0,
            2,
            1.1,
            36.0,
        );
        d.lines_up(&af, x, w, artist_base, 1.1, Align::Left, fg);
        let title_top = (m + 80) as f32;
        let title_bottom = artist_base - 140.0 - 44.0;
        let tf = fit_box(
            Style::new(Font::Display, 250.0).tracked(0.005),
            &title,
            w as f32,
            title_bottom - title_top,
            4,
            0.9,
            72.0,
        );
        d.lines(&tf, x, w, title_top, 0.9, Align::Left, fg);
    }

    // Tour dates.
    d.canvas.fill(Rect::new(m, dates_top, full as u32, 6), fg);
    let label = Style::new(Font::Display, 48.0).tracked(0.04);
    let row = Style::new(Font::Bold, 38.0);
    let label_w = 210;
    let text_x = m + label_w;
    let text_w = (d.w() - m - text_x) as f32;
    let now_text = scene
        .now
        .album
        .clone()
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| scene.now.title.clone());
    let mut rows: Vec<(&str, String)> =
        vec![(if scene.paused { "PAUSED" } else { "NOW" }, now_text)];
    if let Some(n) = &scene.next {
        rows.push(("NEXT", next_line(n)));
        if let Some(t) = &scene.then {
            rows.push(("THEN", next_line(t)));
        }
    }
    for (i, (l, t)) in rows.iter().enumerate() {
        let base = (dates_top + 68 + i as i32 * 62) as f32;
        d.line(label, l, m, label_w, base, Align::Left, fg);
        let (s, t) = fit_line(row, t, text_w, 32.0);
        d.line(s, &t, text_x, text_w as i32, base, Align::Left, fg);
    }
}

// -------------------------------------------------------------- Centre Label

/// A record half out of its sleeve. The cover is the sleeve. The black disc
/// comes out to the right (landscape) or to the bottom (portrait). The centre
/// label is one solid ink from the cover, with the title and the artist.
fn centre_label(d: &mut Draw, scene: &Scene) {
    let label_ink = cover_ink(scene, Colour::Red);
    let on_label = text_on(label_ink);
    let (sleeve, r, lr, cx, cy) = if d.portrait {
        let side = 860u32;
        let sleeve = Rect::new((d.w() - side as i32) / 2, 48, side, side);
        let r = side as f32 * 0.49;
        let lr = r * 0.46;
        let cx = d.w() as f32 / 2.0;
        let cy = sleeve.bottom() as f32 + lr + 26.0;
        (sleeve, r, lr, cx, cy)
    } else {
        let side = 1000u32;
        let sleeve = Rect::new(64, (d.h() - side as i32) / 2, side, side);
        let r = side as f32 * 0.49;
        let lr = r * 0.46;
        let cx = sleeve.right() as f32 + lr + 26.0;
        let cy = d.h() as f32 / 2.0;
        (sleeve, r, lr, cx, cy)
    };

    // The disc, with a lead-in ring and a run-out ring.
    d.canvas.disc(cx, cy, r, Colour::Black);
    d.canvas.ring(cx, cy, r - 22.0, r - 19.0, Colour::White);
    d.canvas.ring(cx, cy, lr + 26.0, lr + 29.0, Colour::White);
    d.canvas.disc(cx, cy, lr, label_ink);
    d.canvas.disc(cx, cy, 11.0, Colour::White);

    // Rim text, in the band between the rings.
    let rim = Style::new(Font::Bold, 30.0).tracked(0.16);
    let rim_r = (lr + 29.0 + r - 22.0) / 2.0 - rim.cap_height() / 2.0;
    let state = if scene.paused {
        "PAUSED"
    } else {
        "NOW PLAYING"
    };
    let max_arc = rim_r * 1.6;
    let fit_rim = |t: &str| text::ellipsize(rim, t, max_arc);
    let white = Colour::White;
    use std::f32::consts::{FRAC_PI_2, PI};
    if d.portrait {
        // The top of the disc is behind the sleeve. The service reads up the
        // left side, the state reads down the right side.
        shape(rim, &fit_rim(&caps(&scene.service))).draw_arc(
            &mut d.canvas,
            cx,
            cy,
            rim_r,
            PI,
            true,
            white,
        );
        shape(rim, &fit_rim(state)).draw_arc(&mut d.canvas, cx, cy, rim_r, 0.0, true, white);
    } else {
        let t = fit_rim(&format!("{} · {state}", caps(&scene.service)));
        shape(rim, &t).draw_arc(&mut d.canvas, cx, cy, rim_r, -FRAC_PI_2, true, white);
    }
    if let Some(n) = &scene.next {
        let t = fit_rim(&format!("NEXT · {}", caps(&n.title)));
        // Below the centre the letters point to the centre, so the
        // baseline is on the outer side of the band.
        shape(rim, &t).draw_arc(
            &mut d.canvas,
            cx,
            cy,
            rim_r + rim.cap_height(),
            FRAC_PI_2,
            false,
            white,
        );
    }

    // The label: the title above the spindle, the artist and the album
    // below it.
    let lw = (lr * 1.55) as i32;
    let lx = (cx - lw as f32 / 2.0) as i32;
    let tf = fit(
        Style::new(Font::Bold, 52.0),
        &scene.now.title,
        lw as f32,
        2,
        30.0,
    );
    d.lines_up(&tf, lx, lw, cy - 34.0, 1.05, Align::Centre, on_label);
    // Below the spindle, each line takes the width of the label at its
    // baseline, less a margin.
    let chord = |base: f32| 2.0 * (lr * lr - (base - cy).powi(2)).max(0.0).sqrt() - 40.0;
    let mut y = cy + 34.0;
    if let Some(a) = &scene.now.artist {
        let st = Style::new(Font::Text, 38.0);
        let (s, t) = fit_line(st, a, chord(y + st.cap_height()), 28.0);
        y += s.cap_height();
        d.line(s, &t, lx, lw, y, Align::Centre, on_label);
        y += 14.0;
    }
    if let Some(a) = &scene.now.album {
        let st = Style::new(Font::Text, 30.0).tracked(0.06);
        let (s, t) = fit_line(st, &caps(a), chord(y + st.cap_height() + 10.0), 28.0);
        y += s.cap_height() + 10.0;
        d.line(s, &t, lx, lw, y, Align::Centre, on_label);
    }

    // The sleeve goes over the disc.
    d.cover(scene, sleeve, Colour::Black);
    d.canvas.outline(sleeve, 4, Colour::Black);
}

// ---------------------------------------------------------------- Riso Print

/// Two spot inks on white, like a risograph print. A block in the second ink
/// sits behind the cover, a small distance out of register. The title is in
/// both inks, also out of register.
fn riso_print(d: &mut Draw, scene: &Scene) {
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
    let m = 72;
    let off = 22;
    let head = Style::new(Font::Bold, 30.0).tracked(0.14);
    let head_text = format!(
        "{} · {}",
        caps(&scene.service),
        if scene.paused {
            "PAUSED"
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
            let cover = Rect::new(m, m, side as u32, side as u32);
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
            let cover = Rect::new(m, (d.h() - side - off) / 2, side as u32, side as u32);
            let x = cover.right() + off + 60;
            let next_base = (cover.bottom() + off) as f32;
            (
                cover,
                x,
                d.w() - m - x,
                cover.y,
                (cover.y + 68, cover.bottom() - 230),
                next_base - 148.0,
                next_base - 78.0,
                next_base,
                2,
            )
        };
    d.canvas.fill(cover.offset(off, off), second);
    d.cover(scene, cover, main);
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

/// The title twice: first in the second ink, moved down and right, then in
/// the main ink.
fn two_ink_lines(d: &mut Draw, f: &Fitted, x: i32, w: i32, top: f32, main: Colour, second: Colour) {
    let shift = (f.style.px * 0.035).round().max(4.0) as i32;
    d.lines(
        f,
        x + shift,
        w,
        top + shift as f32,
        0.9,
        Align::Left,
        second,
    );
    d.lines(f, x, w, top, 0.9, Align::Left, main);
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

//! Now-playing scenes for films and TV episodes.
//!
//! Three layouts, each in landscape and portrait. All three show the full
//! poster (the series poster for an episode):
//!
//! - **Pick**: a TV-guide page. The show or the film is the headline. A box
//!   in one ink from the poster marks the day's pick, with the season and
//!   the episode. A ruled row gives the year, the runtime and the rating.
//! - **OneSheet**: a lobby one-sheet. The ground is one ink from the
//!   poster. The poster is in a black frame. NOW SHOWING, the title and a
//!   billing block are beside it.
//! - **Rental**: a video-rental tape. The poster is the sleeve. The
//!   cassette comes out of the sleeve, with its label and its reels.
//!
//! The rules of the music layouts apply: no account names, no grey, constant
//! slots, states in words, text as solid pixels at 28 px or more. There is no
//! "ends at" time: a pause would make it wrong, and a correction would cost a
//! refresh.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::RgbImage;

use crate::Orientation;
use crate::canvas::{Canvas, Rect};
use crate::ink::{self, text_on};
use crate::nowplaying::{Align, ArtTone, Draw};
use crate::text::{Font, Style, caps, fit_box, fit_line, shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Film,
    Episode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Pick,
    OneSheet,
    Rental,
}

/// One film or episode, as the scenes show it.
#[derive(Clone, Debug)]
pub struct Video {
    pub kind: Kind,
    /// The film title, or the episode title.
    pub title: String,
    /// The name of the show of an episode.
    pub show: Option<String>,
    pub season: Option<String>,
    pub episode: Option<String>,
    pub year: Option<String>,
    /// The age rating as the server gives it.
    pub rating: Option<String>,
    pub runtime_min: Option<u32>,
    /// The poster. For an episode, the poster of the series.
    pub art: Option<RgbImage>,
    /// The service name. Never an account name.
    pub service: String,
    pub paused: bool,
}

pub fn render(
    v: &Video,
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
        Layout::Pick => pick(&mut d, v),
        Layout::OneSheet => one_sheet(&mut d, v),
        Layout::Rental => rental(&mut d, v),
    }
    d.canvas.into_frame(orientation)
}

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn label() -> Style {
    Style::new(Font::Bold, 32.0).tracked(0.2)
}

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.005)
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// One ink from the poster. Never white: the scenes need a field.
fn ink_of(v: &Video, fallback: Colour) -> Colour {
    match v.art.as_ref().and_then(ink::main_ink) {
        Some(c) if c != PAPER => c,
        _ => fallback,
    }
}

/// "52 MIN", "2 H 11 MIN", "2 H".
fn runtime(v: &Video) -> Option<String> {
    let m = v.runtime_min.filter(|m| *m > 0)?;
    Some(match (m / 60, m % 60) {
        (0, m) => format!("{m} MIN"),
        (h, 0) => format!("{h} H"),
        (h, m) => format!("{h} H {m} MIN"),
    })
}

/// "SERIES 2 · EPISODE 5", "EPISODE 5", "SERIES 2", or None.
fn season_episode(v: &Video) -> Option<String> {
    match (clean(&v.season), clean(&v.episode)) {
        (Some(s), Some(e)) => Some(format!("SERIES {s} · EPISODE {e}")),
        (None, Some(e)) => Some(format!("EPISODE {e}")),
        (Some(s), None) => Some(format!("SERIES {s}")),
        _ => None,
    }
}

/// The big name: the show of an episode, or the film title.
fn headline(v: &Video) -> String {
    match v.kind {
        Kind::Episode => clean(&v.show).unwrap_or_else(|| v.title.clone()),
        Kind::Film => v.title.clone(),
    }
}

/// The episode title, when the headline is the show.
fn episode_title(v: &Video) -> Option<String> {
    (v.kind == Kind::Episode && clean(&v.show).is_some())
        .then(|| v.title.trim().to_string())
        .filter(|t| !t.is_empty())
}

fn state(v: &Video, playing: &'static str) -> &'static str {
    if v.paused { "PAUSED" } else { playing }
}

/// The poster in a rect, with the 2 : 3 shape of a poster. The rect is the
/// largest 2 : 3 rect in `space`, at its top left.
fn poster_rect(space: Rect) -> Rect {
    let w = (space.h as f32 * 2.0 / 3.0).min(space.w as f32) as u32;
    let h = (w as f32 * 1.5) as u32;
    Rect::new(space.x, space.y, w, h)
}

// ---------------------------------------------------------------------- Pick

/// A TV-guide page with the programme boxed as the day's pick.
fn pick(d: &mut Draw, v: &Video) {
    let m = 60;
    let pick_ink = ink_of(v, Colour::Yellow);
    let on_pick = text_on(pick_ink);
    let l = label();

    // The values of the ruled row. A missing value has no column.
    let mut row: Vec<(&str, String)> = Vec::new();
    let (box_label, box_main) = match v.kind {
        Kind::Episode => {
            if let Some(y) = clean(&v.year) {
                row.push(("YEAR", y));
            }
            if let Some(r) = runtime(v) {
                row.push(("RUNTIME", r));
            }
            (
                season_episode(v).unwrap_or_else(|| "EPISODE".into()),
                episode_title(v),
            )
        }
        Kind::Film => {
            if let Some(r) = runtime(v) {
                row.push(("RUNTIME", r));
            }
            ("FILM".to_string(), clean(&v.year))
        }
    };
    if let Some(r) = clean(&v.rating) {
        row.push(("RATED", caps(&r)));
    }

    let (poster, col_x, col_w, head_top, head_h, box_r, row_top) = if d.portrait {
        let poster = poster_rect(Rect::new(m, 160, 560, 840));
        let col_x = poster.right() + 40;
        let col_w = d.w() - m - col_x;
        let box_r = Rect::new(m, poster.bottom() + 50, (d.w() - 2 * m) as u32, 220);
        (
            poster,
            col_x,
            col_w,
            170.0,
            800.0,
            box_r,
            box_r.bottom() + 40,
        )
    } else {
        let space = Rect::new(0, 40, 0, 1120);
        let pw = (space.h as f32 * 2.0 / 3.0) as i32;
        let poster = Rect::new(d.w() - m - pw, 40, pw as u32, 1120);
        let col_w = poster.x - 40 - m;
        let box_r = Rect::new(m, 580, col_w as u32, 300);
        (poster, m, col_w, 160.0, 380.0, box_r, 940)
    };
    let full_w = if d.portrait { d.w() - 2 * m } else { col_w };

    d.art(v.art.as_ref(), poster, pick_ink);
    d.canvas.outline(poster, 4, INK);

    // The head of the page.
    d.canvas.fill(Rect::new(m, 40, full_w as u32, 10), INK);
    let hb = 104.0;
    let (hx, hw) = if d.portrait { (m, full_w) } else { (m, col_w) };
    d.line(l, state(v, "NOW WATCHING"), hx, hw, hb, Align::Left, INK);
    let (ss, st) = fit_line(l, &caps(&v.service), hw as f32 * 0.45, 28.0);
    d.line(ss, &st, hx, hw, hb, Align::Right, INK);
    d.canvas.fill(Rect::new(m, 128, full_w as u32, 2), INK);

    // The headline.
    let hf = fit_box(
        display(210.0),
        &caps(&headline(v)),
        col_w as f32,
        head_h,
        4,
        0.9,
        72.0,
    );
    let head_x = if d.portrait { col_x } else { m };
    let head_top = if d.portrait {
        poster.y as f32
    } else {
        head_top
    };
    d.lines(&hf, head_x, col_w, head_top, 0.9, Align::Left, INK);

    // The pick box.
    d.canvas.fill(box_r, pick_ink);
    d.canvas.outline(box_r, 6, INK);
    let bx = box_r.x + 36;
    let bw = box_r.w as i32 - 72;
    let (bl, blt) = fit_line(
        Style::new(Font::Bold, 34.0).tracked(0.15),
        &box_label,
        bw as f32,
        28.0,
    );
    let lb = box_r.y as f32 + 44.0 + bl.cap_height();
    d.line(bl, &blt, bx, bw, lb, Align::Left, on_pick);
    let foot = box_r.bottom() as f32 - 40.0;
    d.line(l, "PICK OF THE DAY", bx, bw, foot, Align::Left, on_pick);
    if let Some(main) = &box_main {
        let mf = fit_box(
            Style::new(Font::Display, 110.0),
            main,
            bw as f32,
            foot - l.cap_height() - 30.0 - (lb + 30.0),
            2,
            0.95,
            48.0,
        );
        d.lines(&mf, bx, bw, lb + 30.0, 0.95, Align::Left, on_pick);
    }

    // The ruled row.
    let rw = full_w;
    d.canvas.fill(Rect::new(m, row_top, rw as u32, 6), INK);
    if !row.is_empty() {
        let n = row.len() as i32;
        let cw = rw / n;
        for (i, (what, val)) in row.iter().enumerate() {
            let x = m + i as i32 * cw + if i > 0 { 28 } else { 0 };
            let w = cw - if i > 0 { 28 } else { 0 } - 12;
            if i > 0 {
                d.canvas
                    .fill(Rect::new(m + i as i32 * cw, row_top + 20, 2, 150), INK);
            }
            d.line(l, what, x, w, (row_top + 70) as f32, Align::Left, INK);
            let (vs, vt) = fit_line(display(88.0), val, w as f32, 40.0);
            d.line(vs, &vt, x, w, (row_top + 150) as f32, Align::Left, INK);
        }
    }
    let end = if d.portrait { d.h() - 50 } else { 1150 };
    d.canvas.fill(Rect::new(m, end, rw as u32, 10), INK);
}

// ----------------------------------------------------------------- One-sheet

/// The framed one-sheet in a cinema lobby, with its billing block.
fn one_sheet(d: &mut Draw, v: &Video) {
    let ground = ink_of(v, Colour::Red);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let l = label();

    // The frame and the poster.
    let (frame, col_x, col_w) = if d.portrait {
        let frame = Rect::new(60, 60, 700, 1020);
        (frame, frame.right() + 40, d.w() - 60 - frame.right() - 40)
    } else {
        let frame = Rect::new(50, 40, 760, 1120);
        (frame, frame.right() + 60, d.w() - 60 - frame.right() - 60)
    };
    d.canvas.fill(frame, INK);
    let poster = Rect::new(frame.x + 30, frame.y + 30, frame.w - 60, frame.h - 60);
    d.art(v.art.as_ref(), poster, ground);
    d.canvas.outline(poster, 3, PAPER);

    let sb = 120.0;
    d.line(
        l,
        state(v, "NOW SHOWING"),
        col_x,
        col_w,
        sb,
        Align::Left,
        fg,
    );
    d.canvas.fill(Rect::new(col_x, 146, col_w as u32, 8), fg);

    // The billing block: year, runtime and the rating in a box.
    let year = clean(&v.year);
    let run = runtime(v);
    let rating = clean(&v.rating).map(|r| caps(&r));
    let what: Vec<&str> = [
        year.as_ref().map(|_| "YEAR"),
        run.as_ref().map(|_| "RUNTIME"),
        rating.as_ref().map(|_| "RATED"),
    ]
    .into_iter()
    .flatten()
    .collect();

    if d.portrait {
        // Beside the frame: the billing, stacked. Under it: the title.
        let mut base = 300.0;
        let big = display(110.0);
        for (val, word) in [(&year, "YEAR"), (&run, "RUNTIME")] {
            if let Some(val) = val {
                d.line(
                    l,
                    word,
                    col_x,
                    col_w,
                    base - 120.0 + l.cap_height(),
                    Align::Left,
                    fg,
                );
                let (s, t) = fit_line(big, val, col_w as f32, 48.0);
                d.line(s, &t, col_x, col_w, base + 20.0, Align::Left, fg);
                base += 220.0;
            }
        }
        if let Some(r) = &rating {
            rating_box(d, r, col_x, (base - 100.0) as i32, 150, fg, ground);
        }
        let x = 60;
        let w = d.w() - 120;
        let mut top = frame.bottom() as f32 + 60.0;
        let tf = fit_box(
            display(180.0),
            &caps(&headline(v)),
            w as f32,
            300.0,
            2,
            0.9,
            64.0,
        );
        let b = d.lines(&tf, x, w, top, 0.9, Align::Left, fg);
        top = b + 40.0;
        if let Some(se) = episode_line(v) {
            let (s, t) = fit_line(Style::new(Font::Bold, 48.0), &se, w as f32, 30.0);
            d.line(s, &t, x, w, top + s.cap_height(), Align::Left, fg);
        }
        let (vs, vt) = fit_line(l, &caps(&v.service), w as f32, 28.0);
        d.line(vs, &vt, x, w, (d.h() - 60) as f32, Align::Left, fg);
    } else {
        let has_ep = episode_line(v).is_some();
        let title_h = if has_ep { 380.0 } else { 520.0 };
        let tf = fit_box(
            display(250.0),
            &caps(&headline(v)),
            col_w as f32,
            title_h,
            3,
            0.9,
            72.0,
        );
        d.lines(&tf, col_x, col_w, 200.0, 0.9, Align::Left, fg);
        if let Some(se) = episode_line(v) {
            let f = fit_box(
                Style::new(Font::Bold, 52.0),
                &se,
                col_w as f32,
                120.0,
                2,
                1.1,
                32.0,
            );
            d.lines(&f, col_x, col_w, 620.0, 1.1, Align::Left, fg);
        }
        d.canvas.fill(Rect::new(col_x, 760, col_w as u32, 2), fg);
        // The values in a row, with the rating box at the end. One size
        // for all values, so that the row fits.
        let side = 112;
        let vals: Vec<&String> = [&year, &run].into_iter().flatten().collect();
        let room = (col_w - if rating.is_some() { side + 40 } else { 0 }) as f32;
        let gap = 50.0;
        let at = |px: f32| {
            vals.iter()
                .map(|t| shape(display(px), t).width)
                .sum::<f32>()
                + gap * vals.len().saturating_sub(1) as f32
        };
        let mut px = 130.0f32;
        while px > 48.0 && at(px) > room {
            px *= 0.95;
        }
        let big = display(px);
        let mut x = col_x;
        let base = 900.0;
        for t in vals {
            let wdt = shape(big, t).width as i32;
            d.line(big, t, x, wdt, base, Align::Left, fg);
            x += wdt + gap as i32;
        }
        if let Some(r) = &rating {
            rating_box(
                d,
                r,
                (col_x + col_w - side).max(x),
                base as i32 - side,
                side,
                fg,
                ground,
            );
        }
        if !what.is_empty() {
            let (s, t) = fit_line(l, &what.join(" · "), col_w as f32, 28.0);
            d.line(s, &t, col_x, col_w, 980.0, Align::Left, fg);
        }
        d.canvas.fill(Rect::new(col_x, 1040, col_w as u32, 2), fg);
        let (vs, vt) = fit_line(l, &caps(&v.service), col_w as f32, 28.0);
        d.line(vs, &vt, col_x, col_w, 1110.0, Align::Left, fg);
    }
}

/// "SERIES 2 · EPISODE 5 · The Flood Gate", for an episode.
fn episode_line(v: &Video) -> Option<String> {
    let t = episode_title(v);
    match (season_episode(v), t) {
        (Some(se), Some(t)) => Some(format!("{se} · {t}")),
        (Some(se), None) => Some(se),
        (None, Some(t)) => Some(t),
        _ => None,
    }
}

/// The rating in a solid box of `fg`, with the text in `ground`.
fn rating_box(d: &mut Draw, r: &str, x: i32, y: i32, side: i32, fg: Colour, ground: Colour) {
    let (s, t) = fit_line(display(side as f32 * 0.8), r, side as f32 - 16.0, 36.0);
    let w = (shape(s, &t).width as i32 + 32).max(side);
    let b = Rect::new(x, y, w as u32, side as u32);
    d.canvas.fill(b, fg);
    let base = y as f32 + (side as f32 + s.cap_height()) / 2.0;
    d.line(s, &t, x, w, base, Align::Centre, ground);
}

// -------------------------------------------------------------------- Rental

/// A video-rental tape: the poster is the sleeve, the cassette comes out of
/// it with its label and its reels.
fn rental(d: &mut Draw, v: &Video) {
    let ground = ink_of(v, Colour::Blue);
    let fg = text_on(ground);
    let sticker = if ground == Colour::Red {
        Colour::Yellow
    } else {
        Colour::Red
    };
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let l = label();

    // The label of the cassette: the episode, or the film.
    let (label_big, label_small) = match v.kind {
        Kind::Episode => (
            match (clean(&v.season), clean(&v.episode)) {
                (Some(s), Some(e)) => format!("S{s} · E{e}"),
                (None, Some(e)) => format!("EPISODE {e}"),
                _ => caps(&headline(v)),
            },
            episode_title(v),
        ),
        Kind::Film => (
            caps(&v.title),
            clean(&v.year).map(|y| match runtime(v) {
                Some(r) => format!("{y} · {r}"),
                None => y,
            }),
        ),
    };
    let running = runtime(v).map(|r| format!("RUNNING TIME APPROX. {r}"));
    let year_line = match (clean(&v.year), &running) {
        (Some(y), Some(r)) => Some(format!("{y} · {r}")),
        (Some(y), None) => Some(y),
        (None, Some(r)) => Some(r.clone()),
        _ => None,
    };

    let (sleeve, cassette, head_x, head_w, head_top, head_h, foot_y) = if d.portrait {
        let sleeve = Rect::new(60, 60, 660, 990);
        let cassette = Rect::new(60, 1090, 1080, 400);
        let hx = sleeve.right() + 40;
        (sleeve, cassette, hx, d.w() - 60 - hx, 150.0, 700.0, 1520)
    } else {
        let sleeve = Rect::new(60, 110, 646, 950);
        let cassette = Rect::new(520, 330, 980, 540);
        let hx = sleeve.right() + 40;
        (sleeve, cassette, hx, d.w() - 60 - hx, 140.0, 170.0, 1090)
    };

    // The floor.
    let floor = Rect::new(0, foot_y, d.w() as u32, (d.h() - foot_y) as u32);
    d.canvas.fill(floor, INK);
    let fb = foot_y as f32 + (floor.h as f32 + l.cap_height()) / 2.0;
    d.line(
        l,
        state(v, "NOW WATCHING"),
        60,
        d.w() - 120,
        fb,
        Align::Left,
        PAPER,
    );
    let (ss, st) = fit_line(l, &caps(&v.service), (d.w() - 120) as f32 * 0.45, 28.0);
    d.line(ss, &st, 60, d.w() - 120, fb, Align::Right, PAPER);

    cassette_body(d, cassette, ground, &label_big, label_small.as_deref());

    // The sleeve: a black case around the poster.
    d.canvas.fill(sleeve, INK);
    let poster = Rect::new(sleeve.x + 18, sleeve.y + 18, sleeve.w - 36, sleeve.h - 36);
    d.art(v.art.as_ref(), poster, ground);
    // Stickers on the sleeve: the rating, and the episode number.
    let sx = sleeve.right() as f32 - 120.0;
    if let Some(r) = clean(&v.rating) {
        sticker_disc(
            d,
            sx,
            sleeve.y as f32 + 120.0,
            84.0,
            PAPER,
            "RATED",
            &caps(&r),
        );
    }
    if v.kind == Kind::Episode
        && let Some(e) = clean(&v.episode)
    {
        sticker_disc(
            d,
            sx - 10.0,
            sleeve.y as f32 + 320.0,
            96.0,
            sticker,
            "EP",
            &e,
        );
    }

    // The headline above the cassette (landscape) or beside the sleeve.
    let hf = fit_box(
        display(120.0),
        &caps(&headline(v)),
        head_w as f32,
        head_h,
        if d.portrait { 4 } else { 2 },
        0.9,
        56.0,
    );
    let hb = d.lines(&hf, head_x, head_w, head_top, 0.9, Align::Left, fg);
    if let Some(y) = &year_line {
        let (x, w, base) = if d.portrait {
            (head_x, head_w, hb + 70.0)
        } else {
            (head_x, head_w, (cassette.bottom() + 90) as f32)
        };
        let f = fit_box(
            Style::new(Font::Bold, 34.0).tracked(0.08),
            y,
            w as f32,
            90.0,
            2,
            1.25,
            28.0,
        );
        d.lines(&f, x, w, base - f.style.cap_height(), 1.25, Align::Left, fg);
    }
}

/// A round sticker with a small word over a large value.
fn sticker_disc(d: &mut Draw, cx: f32, cy: f32, r: f32, c: Colour, word: &str, val: &str) {
    d.canvas.disc(cx, cy, r + 6.0, INK);
    d.canvas.disc(cx, cy, r, c);
    let t = text_on(c);
    let w = (r * 1.6) as i32;
    let x = (cx - r * 0.8) as i32;
    let ws = Style::new(Font::Bold, 28.0).tracked(0.1);
    d.line(ws, word, x, w, cy - r * 0.32, Align::Centre, t);
    let (vs, vt) = fit_line(display(r * 0.95), val, w as f32, 32.0);
    d.line(vs, &vt, x, w, cy + r * 0.62, Align::Centre, t);
}

/// A cassette: black shell, white label at the top, a window with two
/// reels and the tape between them, and grip ridges at the end.
fn cassette_body(d: &mut Draw, r: Rect, ground: Colour, big: &str, small: Option<&str>) {
    let covered = if d.portrait { 0.05 } else { 0.21 };
    d.canvas.fill(r, INK);
    let w = r.w as i32;
    let h = r.h as i32;
    // The label. In landscape the left part is under the sleeve, so the
    // label text starts where the sleeve ends.
    let lab = Rect::new(
        r.x + (w as f32 * covered) as i32,
        r.y + 30,
        (w as f32 * (0.95 - covered)) as u32,
        (h as f32 * 0.32) as u32,
    );
    d.canvas.fill(lab, PAPER);
    d.canvas
        .fill(Rect::new(lab.x, lab.y + 12, lab.w, 6), ground);
    let tx = lab.x + 24;
    let tw = lab.w as i32 - 48;
    let (bs, bt) = fit_line(display(lab.h as f32 * 0.46), big, tw as f32, 40.0);
    let bb = lab.y as f32 + 30.0 + bs.cap_height() + 10.0;
    d.line(bs, &bt, tx, tw, bb, Align::Left, INK);
    if let Some(s) = small {
        let (ss, st) = fit_line(Style::new(Font::Bold, 34.0), s, tw as f32, 28.0);
        d.line(
            ss,
            &st,
            tx,
            tw,
            (lab.bottom() - 18) as f32,
            Align::Left,
            INK,
        );
    }
    // The window and the reels.
    let win = Rect::new(
        r.x + (w as f32 * 0.36) as i32,
        r.y + (h as f32 * 0.48) as i32,
        (w as f32 * 0.46) as u32,
        (h as f32 * 0.38) as u32,
    );
    d.canvas.fill(win, PAPER);
    d.canvas.outline(win, 6, ground);
    let cy = win.y as f32 + win.h as f32 / 2.0;
    let rr = win.h as f32 * 0.36;
    let c1 = win.x as f32 + win.w as f32 * 0.24;
    let c2 = win.x as f32 + win.w as f32 * 0.76;
    // The tape: the left reel is full, the right reel is near empty.
    d.canvas.fill(
        Rect::new(c1 as i32, (cy + rr * 0.86) as i32, (c2 - c1) as u32, 8),
        INK,
    );
    d.canvas.disc(c1, cy, rr, INK);
    d.canvas.disc(c2, cy, rr * 0.55, INK);
    for c in [c1, c2] {
        d.canvas.disc(c, cy, rr * 0.36, PAPER);
        d.canvas.disc(c, cy, rr * 0.16, INK);
    }
    // Grip ridges at the right end.
    let gx = r.right() - 70;
    for i in 0..5 {
        d.canvas
            .fill(Rect::new(gx + i * 12, win.y, 5, win.h), ground);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtimes_read_plainly() {
        let mut v = Video {
            kind: Kind::Film,
            title: "T".into(),
            show: None,
            season: None,
            episode: None,
            year: None,
            rating: None,
            runtime_min: Some(131),
            art: None,
            service: "Plex".into(),
            paused: false,
        };
        assert_eq!(runtime(&v).as_deref(), Some("2 H 11 MIN"));
        v.runtime_min = Some(52);
        assert_eq!(runtime(&v).as_deref(), Some("52 MIN"));
        v.runtime_min = Some(120);
        assert_eq!(runtime(&v).as_deref(), Some("2 H"));
        // Every layout draws with no credits.
        let p = PanelProfile::inky_impression_13();
        for kind in [Kind::Film, Kind::Episode] {
            v.kind = kind;
            v.runtime_min = None;
            for layout in [Layout::Pick, Layout::OneSheet, Layout::Rental] {
                for o in [Orientation::Landscape, Orientation::Portrait] {
                    render(&v, layout, &p, o, ArtTone::default());
                }
            }
        }
    }
}

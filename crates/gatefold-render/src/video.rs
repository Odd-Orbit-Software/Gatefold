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
//! - **Rental**: a video-rental tape. The poster is the sleeve, a VHS
//!   slipcase with its marks, a sticker and the thumb notch. The cassette
//!   comes out of the case, label face up, with its reels and its label.
//!
//! The rules of the music layouts apply: no account names, no grey text, constant
//! slots, states in words, text as solid pixels at 28 px or more. There is no
//! "ends at" time: a pause would make it wrong, and a correction would cost a
//! refresh.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::RgbImage;

use crate::Orientation;
use crate::canvas::{Canvas, Rect};
use crate::ink::{self, text_on};
use crate::nowplaying::{Align, ArtTone, Draw};
use crate::text::{Fitted, Font, Style, caps, fit_box, fit_line, shape};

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
            match (clean(&v.season), clean(&v.episode), episode_title(v)) {
                // Series mode: the season, with no episode.
                (Some(s), None, None) => ("ALL EPISODES".into(), Some(format!("SERIES {s}"))),
                _ => (
                    season_episode(v).unwrap_or_else(|| "EPISODE".into()),
                    episode_title(v),
                ),
            }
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
    // Constant slots: with no values, the row says so in words.
    if row.is_empty() {
        row = ["YEAR", "RUNTIME", "RATED"]
            .into_iter()
            .map(|w| (w, "NOT LISTED".to_string()))
            .collect();
    }
    let box_main = box_main.or_else(|| {
        Some(match v.kind {
            Kind::Film => "YEAR NOT LISTED".into(),
            Kind::Episode => "NOT LISTED".into(),
        })
    });

    let (poster, col_x, col_w, head_top, head_h, box_r, row_top) = if d.portrait {
        let poster = poster_rect(Rect::new(m, 160, 640, 960));
        let col_x = poster.right() + 40;
        let col_w = d.w() - m - col_x;
        let box_r = Rect::new(col_x, poster.bottom() - 340, col_w as u32, 340);
        (
            poster,
            col_x,
            col_w,
            170.0,
            460.0,
            box_r,
            poster.bottom() + 60,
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

    d.art_or_title(v.art.as_ref(), poster, pick_ink, &headline(v));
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
                d.canvas.fill(
                    Rect::new(
                        m + i as i32 * cw,
                        row_top + 20,
                        2,
                        if d.portrait { 200 } else { 150 },
                    ),
                    INK,
                );
            }
            d.line(l, what, x, w, (row_top + 70) as f32, Align::Left, INK);
            let (vs, vt) = fit_line(
                display(if d.portrait { 120.0 } else { 88.0 }),
                val,
                w as f32,
                40.0,
            );
            d.line(
                vs,
                &vt,
                x,
                w,
                (row_top + if d.portrait { 200 } else { 150 }) as f32,
                Align::Left,
                INK,
            );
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
    d.art_or_title(v.art.as_ref(), poster, PAPER, &headline(v));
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

    if d.portrait {
        // Beside the frame: the billing, stacked. Under it: the title.
        // The values read on their own: "2023", "52 MIN", and the rating
        // box carries its own word.
        let mut base = 300.0;
        let big = display(110.0);
        for val in [&year, &run].into_iter().flatten() {
            let (s, t) = fit_line(big, val, col_w as f32, 48.0);
            d.line(s, &t, col_x, col_w, base, Align::Left, fg);
            base += 160.0;
        }
        if let Some(r) = &rating {
            rating_box(d, r, col_x, (base - 90.0) as i32, 150, fg, ground);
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
        episode_lines(d, v, x, w, top, fg);
        let (vs, vt) = fit_line(l, &caps(&v.service), w as f32, 28.0);
        d.line(vs, &vt, x, w, (d.h() - 60) as f32, Align::Left, fg);
    } else {
        let has_ep = has_episode_line(v);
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
        episode_lines(d, v, col_x, col_w, 590.0, fg);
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
        // With no year and no runtime, the rating box starts the row.
        let no_values = vals.is_empty();
        for t in vals {
            let wdt = shape(big, t).width as i32;
            d.line(big, t, x, wdt, base, Align::Left, fg);
            x += wdt + gap as i32;
        }
        if let Some(r) = &rating {
            rating_box(
                d,
                r,
                if no_values {
                    col_x
                } else {
                    (col_x + col_w - side).max(x)
                },
                base as i32 - side,
                side,
                fg,
                ground,
            );
        }
        d.canvas.fill(Rect::new(col_x, 1040, col_w as u32, 2), fg);
        let (vs, vt) = fit_line(l, &caps(&v.service), col_w as f32, 28.0);
        d.line(vs, &vt, col_x, col_w, 1110.0, Align::Left, fg);
    }
}

/// Two lines for an episode: "SERIES 2 · EPISODE 5" in the label style,
/// then the episode title. The cap top of the first line is at `top`.
fn episode_lines(d: &mut Draw, v: &Video, x: i32, w: i32, top: f32, fg: Colour) {
    let mut base = top;
    // Series mode: the series number fills the place of the episode title.
    if let (Some(s), None, None) = (clean(&v.season), clean(&v.episode), episode_title(v)) {
        let (st, t) = fit_line(
            Style::new(Font::Bold, 52.0),
            &format!("Series {s}"),
            w as f32,
            32.0,
        );
        base += st.cap_height();
        d.line(st, &t, x, w, base, Align::Left, fg);
        return;
    }
    if let Some(se) = season_episode(v) {
        let st = Style::new(Font::Bold, 34.0).tracked(0.15);
        let (s, t) = fit_line(st, &se, w as f32, 28.0);
        base += s.cap_height();
        d.line(s, &t, x, w, base, Align::Left, fg);
        base += 22.0;
    }
    if let Some(t) = episode_title(v) {
        let (s, t) = fit_line(Style::new(Font::Bold, 52.0), &t, w as f32, 32.0);
        base += s.cap_height() + 16.0;
        d.line(s, &t, x, w, base, Align::Left, fg);
    }
}

fn has_episode_line(v: &Video) -> bool {
    season_episode(v).is_some() || episode_title(v).is_some()
}

/// The rating in a solid box of `fg`, with the text in `ground`: the word
/// RATED at the top and the rating under it, so the box labels itself.
fn rating_box(d: &mut Draw, r: &str, x: i32, y: i32, side: i32, fg: Colour, ground: Colour) {
    let word = Style::new(Font::Bold, 28.0).tracked(0.12);
    let top = 14.0 + word.cap_height();
    let room = side as f32 - top - 28.0;
    let (s, t) = fit_line(display(room * 1.25), r, side as f32 * 1.6, 36.0);
    let w = (shape(s, &t).width as i32 + 32)
        .max(shape(word, "RATED").width as i32 + 28)
        .max(side);
    let b = Rect::new(x, y, w as u32, side as u32);
    d.canvas.fill(b, fg);
    d.line(word, "RATED", x, w, y as f32 + top, Align::Centre, ground);
    let base = (y + side) as f32 - 16.0;
    d.line(s, &t, x, w, base, Align::Centre, ground);
}

// -------------------------------------------------------------------- Rental

// ------------------------------------------------------------ rental

/// True when the centre of pixel (`x`, `y`) is in `r` with round corners
/// of radius `rad`.
fn in_round_rect(x: i32, y: i32, r: Rect, rad: f32) -> bool {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (x0, y0) = (r.x as f32, r.y as f32);
    let (x1, y1) = (r.right() as f32, r.bottom() as f32);
    if px < x0 || px > x1 || py < y0 || py > y1 {
        return false;
    }
    let dx = (x0 + rad - px).max(px - (x1 - rad)).max(0.0);
    let dy = (y0 + rad - py).max(py - (y1 - rad)).max(0.0);
    dx * dx + dy * dy <= rad * rad
}

/// A rect with round corners of radius `rad`. Pixel centres decide.
fn round_rect(d: &mut Draw, r: Rect, rad: f32, c: Colour) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if in_round_rect(x, y, r, rad) {
                d.canvas.set(x, y, c);
            }
        }
    }
}

/// Dark grey for the moulded details of the tape: black with one white
/// pixel in four. The panel has no grey ink. Never use it for text.
fn moulding(x: i32, y: i32) -> Colour {
    if x % 2 == 0 && y % 2 == 0 { PAPER } else { INK }
}

/// A frame line of `t` pixels in dark grey around the inside of a round
/// rect.
fn moulded_edge(d: &mut Draw, r: Rect, rad: f32, t: i32) {
    let inner = Rect::new(r.x + t, r.y + t, r.w - 2 * t as u32, r.h - 2 * t as u32);
    let ri = (rad - t as f32).max(0.0);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if in_round_rect(x, y, r, rad) && !in_round_rect(x, y, inner, ri) {
                d.canvas.set(x, y, moulding(x, y));
            }
        }
    }
}

/// The marks of the tape: yellow on most grounds.
fn mark_ink(ground: Colour) -> Colour {
    if ground == Colour::Yellow {
        PAPER
    } else {
        Colour::Yellow
    }
}

/// A VHS cassette, label face up, 1.82 : 1: a black shell with the arrow
/// and the VHS mark along the top, two windows with the reels (a full pack
/// at the left, a near-empty one at the right), and the paper label in the
/// middle. The moulded details are dark grey (see [`moulding`]), the arrow
/// and the screws white.
fn tape_face(d: &mut Draw, r: Rect, ground: Colour, big: &str, small: Option<&str>) {
    let (x0, y0) = (r.x as f32, r.y as f32);
    let (w, h) = (r.w as f32, r.h as f32);
    let px = |f: f32| (x0 + w * f) as i32;
    let py = |f: f32| (y0 + h * f) as i32;

    // The shell.
    round_rect(d, r, w * 0.022, INK);
    // The ribbed grip along the top edge, with a smooth band for the arrow.
    let (rib_top, rib_bot) = (py(0.05), py(0.24));
    let mut y = rib_top;
    while y < rib_bot {
        for yy in y..y + 4 {
            for x in px(0.04)..px(0.96) {
                if x < px(0.44) || x >= px(0.56) {
                    d.canvas.set(x, yy, moulding(x, yy));
                }
            }
        }
        y += 11;
    }
    // The recess around the windows and the label.
    moulded_edge(
        d,
        Rect::new(px(0.04), py(0.29), (w * 0.92) as u32, (h * 0.6) as u32),
        w * 0.03,
        5,
    );
    // The arrow: the side that goes into the player.
    let (ax, ay, ah) = (x0 + w * 0.5, y0 + h * 0.1, h * 0.065);
    for i in 0..ah as i32 {
        let half = (i as f32 * 0.75) as i32;
        d.canvas.fill(
            Rect::new(ax as i32 - half, ay as i32 + i, (2 * half + 1) as u32, 1),
            PAPER,
        );
    }
    // The VHS mark at the top right.
    let mark = Style::new(Font::Display, (h * 0.075).max(28.0));
    let mw = shape(mark, "VHS").width;
    let mi = mark_ink(ground);
    let mbox = Rect::new(
        px(0.955) - mw as i32 - 20,
        py(0.075),
        (mw + 20.0) as u32,
        (mark.cap_height() + 16.0) as u32,
    );
    d.canvas.outline(mbox, 3, mi);
    d.line(
        mark,
        "VHS",
        mbox.x,
        mbox.w as i32,
        mbox.y as f32 + 8.0 + mark.cap_height(),
        Align::Centre,
        mi,
    );

    // The windows, with the reels seen through clear plastic.
    let win_y = py(0.36);
    let win_h = (h * 0.46) as u32;
    for (wx, pack) in [(0.075_f32, 0.118_f32), (0.705, 0.075)] {
        let win = Rect::new(px(wx), win_y, (w * 0.22) as u32, win_h);
        moulded_edge(d, win.grow(6), w * 0.036, 6);
        round_rect(d, win, w * 0.03, PAPER);
        let cx = win.x as f32 + win.w as f32 * if wx < 0.5 { 0.56 } else { 0.44 };
        let cy = win.y as f32 + win.h as f32 / 2.0;
        let hub = w * 0.048;
        let rad = w * pack;
        for yy in win.y..win.bottom() {
            for xx in win.x..win.right() {
                // Only inside the window.
                if d.canvas.get(xx, yy) != Some(PAPER.code()) {
                    continue;
                }
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let black = if dist < hub * 0.3 {
                    true
                } else if dist < hub {
                    // Six teeth on the inside of the hub ring.
                    let a = dy.atan2(dx).rem_euclid(std::f32::consts::TAU / 6.0);
                    dist > hub - 6.0 || (dist < hub * 0.55 && a < 0.35)
                } else {
                    dist < rad
                };
                if black {
                    d.canvas.set(xx, yy, INK);
                }
            }
        }
        // The tape runs from the outside of the pack to the guide at the
        // outer top corner of the window, toward the door.
        let left = wx < 0.5;
        let guide = (
            if left {
                win.x as f32 + 10.0
            } else {
                win.right() as f32 - 10.0
            },
            win.y as f32 + 10.0,
        );
        let (gx, gy) = (guide.0 - cx, guide.1 - cy);
        let dist = (gx * gx + gy * gy).sqrt();
        if dist > rad {
            let base = gy.atan2(gx);
            let turn = (rad / dist).acos();
            // The tangent on the outer side of the reel.
            let a = if left { base - turn } else { base + turn };
            let (tx0, ty0) = (cx + rad * a.cos(), cy + rad * a.sin());
            let steps = dist as i32;
            for i in 0..=steps {
                let f = i as f32 / steps as f32;
                let (lx, ly) = (tx0 + (guide.0 - tx0) * f, ty0 + (guide.1 - ty0) * f);
                for yy in (ly - 2.0) as i32..=(ly + 2.0) as i32 {
                    for xx in (lx - 2.0) as i32..=(lx + 2.0) as i32 {
                        if d.canvas.get(xx, yy) == Some(PAPER.code()) {
                            d.canvas.set(xx, yy, INK);
                        }
                    }
                }
            }
        }
    }

    // The label.
    let lab = Rect::new(px(0.315), py(0.33), (w * 0.37) as u32, (h * 0.52) as u32);
    moulded_edge(d, lab.grow(7), 12.0, 6);
    round_rect(d, lab, 6.0, PAPER);
    let tx = lab.x + 22;
    let tw = lab.w as i32 - 44;
    let pen = if ground == Colour::Blue {
        Colour::Red
    } else {
        Colour::Blue
    };
    let lh = lab.h as f32;
    let head_base = lab.y as f32 + lh * 0.3;
    let (bs, bigt) = fit_line(display(lh * 0.26), big, tw as f32, 32.0);
    d.line(bs, &bigt, tx, tw, head_base, Align::Left, INK);
    d.canvas.fill(
        Rect::new(tx, (head_base + lh * 0.06) as i32, tw as u32, 4),
        Colour::Red,
    );
    // Pen lines, with the episode title on the first one.
    let foot_top = lab.bottom() as f32 - lh * 0.2;
    let first = head_base + lh * 0.27;
    let pitch = lh * 0.17;
    let mut ry = first;
    while ry < foot_top - 4.0 {
        d.canvas.fill(Rect::new(tx, ry as i32, tw as u32, 2), pen);
        ry += pitch;
    }
    if let Some(sm) = small {
        let px_size = (pitch * 0.72).clamp(28.0, 46.0);
        let f = fit_box(
            Style::new(Font::Bold, px_size),
            sm,
            tw as f32,
            pitch * 2.0,
            2,
            pitch / px_size,
            28.0,
        );
        d.lines(
            &f,
            tx,
            tw,
            first - 8.0 - f.style.cap_height(),
            pitch / f.style.px,
            Align::Left,
            pen,
        );
    }
    // The foot of the label: the tape length and the speed.
    d.canvas
        .fill(Rect::new(tx, foot_top as i32, tw as u32, 2), INK);
    let small_l = Style::new(Font::Bold, (lh * 0.1).clamp(28.0, 34.0)).tracked(0.06);
    let fb = foot_top + (lab.bottom() as f32 - foot_top + small_l.cap_height()) / 2.0;
    d.line(small_l, "T-120", tx, tw, fb, Align::Left, INK);
    d.line(small_l, "SP", tx, tw, fb, Align::Right, INK);

    // Two screws along the near edge.
    for f in [0.06_f32, 0.94] {
        d.canvas.ring(x0 + w * f, y0 + h * 0.94, 5.0, 9.0, PAPER);
    }
}

/// The sleeve: the poster in a slipcase, with the VHS and Hi-Fi marks
/// and a round BE KIND REWIND sticker.
fn sleeve(d: &mut Draw, v: &Video, r: Rect) {
    // The thumb notch in the open (right) edge of the case: a cut-out with
    // round corners, half-way down. What is behind the sleeve shows through
    // it, so keep those pixels and put them back at the end.
    let depth = (r.w as f32 * 0.055).round() as i32;
    let tall = (r.h as f32 * 0.2).round() as i32;
    let notch = Rect::new(
        r.right() - depth,
        r.y + (r.h as i32 - tall) / 2,
        depth as u32 * 2,
        tall as u32,
    );
    let behind: Vec<(i32, i32, u8)> = (notch.y..notch.bottom())
        .flat_map(|y| (notch.x..r.right()).map(move |x| (x, y)))
        .filter_map(|(x, y)| d.canvas.get(x, y).map(|c| (x, y, c)))
        .collect();
    d.canvas.fill(r, INK);
    let poster = Rect::new(r.x + 10, r.y + 10, r.w - 20, r.h - 20);
    d.art_or_title(v.art.as_ref(), poster, PAPER, &headline(v));
    // The worn edge of the card: a white line inside the black edge.
    d.canvas
        .outline(Rect::new(r.x + 10, r.y + 10, r.w - 20, r.h - 20), 3, PAPER);
    let s = (r.w as f32 / 560.0).clamp(0.7, 1.2);
    // VHS, in a box on a black chip at the top left.
    let mark = Style::new(Font::Display, 44.0 * s);
    let mw = shape(mark, "VHS").width;
    let chip = Rect::new(
        r.x + (34.0 * s) as i32,
        r.y + (34.0 * s) as i32,
        (mw + 40.0 * s) as u32,
        (mark.cap_height() + 36.0 * s) as u32,
    );
    d.canvas.fill(chip, INK);
    let inner = Rect::new(
        chip.x + (8.0 * s) as i32,
        chip.y + (8.0 * s) as i32,
        chip.w - (16.0 * s) as u32,
        chip.h - (16.0 * s) as u32,
    );
    d.canvas.outline(inner, 3, PAPER);
    d.line(
        mark,
        "VHS",
        inner.x,
        inner.w as i32,
        inner.y as f32 + (inner.h as f32 + mark.cap_height()) / 2.0,
        Align::Centre,
        PAPER,
    );
    // HI-FI STEREO at the top right.
    let hi = Style::new(Font::Display, 40.0 * s);
    let st = Style::new(Font::Bold, 28.0).tracked(0.12);
    let hw = shape(hi, "HI-FI").width.max(shape(st, "STEREO").width);
    let hchip = Rect::new(
        r.right() - (34.0 * s) as i32 - (hw + 28.0 * s) as i32,
        chip.y,
        (hw + 28.0 * s) as u32,
        (hi.cap_height() + st.cap_height() + 46.0 * s) as u32,
    );
    d.canvas.fill(hchip, INK);
    let hb = hchip.y as f32 + 12.0 * s + hi.cap_height();
    d.line(
        hi,
        "HI-FI",
        hchip.x,
        hchip.w as i32,
        hb,
        Align::Centre,
        PAPER,
    );
    d.line(
        st,
        "STEREO",
        hchip.x,
        hchip.w as i32,
        hb + 12.0 * s + st.cap_height(),
        Align::Centre,
        PAPER,
    );
    // The sticker, at the left, a third of the way down.
    let rad = 74.0 * s;
    let (cx, cy) = (r.x as f32 + 40.0 * s + rad, r.y as f32 + r.h as f32 * 0.42);
    d.canvas.disc(cx, cy, rad + 5.0, INK);
    d.canvas.disc(cx, cy, rad, Colour::Yellow);
    d.canvas.ring(cx, cy, rad - 12.0 * s, rad - 8.0 * s, INK);
    let sl = Style::new(Font::Display, 34.0 * s);
    d.line(
        sl,
        "BE KIND",
        (cx - rad) as i32,
        (2.0 * rad) as i32,
        cy - 6.0 * s,
        Align::Centre,
        INK,
    );
    d.line(
        sl,
        "REWIND",
        (cx - rad) as i32,
        (2.0 * rad) as i32,
        cy + 6.0 * s + sl.cap_height(),
        Align::Centre,
        INK,
    );

    // The notch: the black edge of the card follows the cut, then the
    // pixels from behind fill the cut.
    let edge = 10;
    let lip = Rect::new(
        notch.x - edge,
        notch.y - edge,
        notch.w + edge as u32,
        notch.h + 2 * edge as u32,
    );
    for y in lip.y..lip.bottom() {
        for x in lip.x..r.right() {
            if in_round_rect(x, y, lip, (depth + edge) as f32) {
                d.canvas.set(x, y, INK);
            }
        }
    }
    // The worn white edge of the card follows the cut too, so the cut reads
    // on a dark poster in front of the black tape.
    let worn = Rect::new(lip.x - 3, lip.y - 3, lip.w + 3, lip.h + 6);
    for y in worn.y..worn.bottom() {
        for x in worn.x..poster.right() {
            if in_round_rect(x, y, worn, (depth + edge + 3) as f32)
                && !in_round_rect(x, y, lip, (depth + edge) as f32)
            {
                d.canvas.set(x, y, PAPER);
            }
        }
    }
    for (x, y, code) in behind {
        if in_round_rect(x, y, notch, depth as f32)
            && let Some(c) = Colour::from_code(code)
        {
            d.canvas.set(x, y, c);
        }
    }
}

/// A video-rental tape: the poster is the sleeve, a VHS slipcase. The tape
/// comes out from behind the open edge of the case, label face up.
fn rental(d: &mut Draw, v: &Video) {
    let ground = ink_of(v, Colour::Blue);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let l = label();
    let (big, small) = match v.kind {
        Kind::Episode => (
            match (clean(&v.season), clean(&v.episode)) {
                (Some(s), Some(e)) => format!("S{s} · E{e}"),
                (None, Some(e)) => format!("EPISODE {e}"),
                (Some(s), None) => format!("SERIES {s}"),
                _ => caps(&headline(v)),
            },
            episode_title(v),
        ),
        Kind::Film => (caps(&v.title), {
            let parts: Vec<String> = [clean(&v.year), runtime(v).map(|r| r.to_lowercase())]
                .into_iter()
                .flatten()
                .collect();
            (!parts.is_empty()).then(|| parts.join(" · "))
        }),
    };
    let meta = {
        let rated = clean(&v.rating).map(|r| format!("RATED {}", caps(&r)));
        let parts: Vec<String> = [season_episode(v), clean(&v.year), rated, runtime(v)]
            .into_iter()
            .flatten()
            .collect();
        parts
    };
    let m = 60;
    let foot_y = d.h() - 100;
    // The floor: the state and the service.
    d.canvas.fill(Rect::new(0, foot_y, d.w() as u32, 100), INK);
    let fb = foot_y as f32 + (100.0 + l.cap_height()) / 2.0;
    d.line(
        l,
        state(v, "NOW WATCHING"),
        m,
        d.w() - 2 * m,
        fb,
        Align::Left,
        PAPER,
    );
    let (ss, st) = fit_line(l, &caps(&v.service), (d.w() - 2 * m) as f32 * 0.45, 28.0);
    d.line(ss, &st, m, d.w() - 2 * m, fb, Align::Right, PAPER);

    let head =
        |d: &mut Draw, x: i32, w: i32, top: f32, hmax: f32, lines: usize, a: Align, px: f32| {
            let hf = fit_box(
                display(px),
                &caps(&headline(v)),
                w as f32,
                hmax,
                lines,
                0.9,
                56.0,
            );
            let hb = d.lines(&hf, x, w, top, 0.9, a, fg);
            if !meta.is_empty() {
                // Break the line only between the items, never inside
                // "1 H 45 MIN".
                // One line if it fits at 28 px or more. Else break between
                // the items at 34 px.
                let joined = meta.join(" · ");
                let base = Style::new(Font::Bold, 34.0).tracked(0.08);
                let st = (28..=34)
                    .rev()
                    .map(|px| base.with_px(px as f32))
                    .find(|st| shape(*st, &joined).width <= w as f32)
                    .unwrap_or(base);
                let mut lines: Vec<String> = Vec::new();
                for part in &meta {
                    match lines.last_mut() {
                        Some(last) if shape(st, &format!("{last} · {part}")).width <= w as f32 => {
                            *last = format!("{last} · {part}");
                        }
                        Some(last) => {
                            last.push_str(" ·");
                            lines.push(part.clone());
                        }
                        None => lines.push(part.clone()),
                    }
                }
                let f = Fitted { style: st, lines };
                d.lines(&f, x, w, hb + 36.0, 1.25, a, fg);
            }
        };
    let tape_h = |w: u32| (w as f32 / 1.82) as u32;
    let (vw, portrait) = (d.w(), d.portrait);
    if portrait {
        // The case at the top left with the headline beside it. The tape
        // comes out under it, to the right.
        let sl = Rect::new(m, m, 600, 900);
        let tw = 1000;
        let tape = Rect::new(
            vw - m - tw as i32,
            foot_y - 50 - tape_h(tw) as i32,
            tw,
            tape_h(tw),
        );
        tape_face(d, tape, ground, &big, small.as_deref());
        sleeve(d, v, sl);
        let hx = sl.right() + 44;
        head(d, hx, vw - m - hx, 90.0, 560.0, 5, Align::Left, 130.0);
    } else {
        // The case at the left. The tape comes out of it to the right, under
        // the headline.
        let sl = Rect::new(m, m, 620, 930);
        let tw = 980;
        let tape = Rect::new(vw - m - tw as i32, 440, tw, tape_h(tw));
        tape_face(d, tape, ground, &big, small.as_deref());
        sleeve(d, v, sl);
        let hx = sl.right() + 50;
        head(d, hx, vw - m - hx, 90.0, 220.0, 2, Align::Left, 120.0);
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

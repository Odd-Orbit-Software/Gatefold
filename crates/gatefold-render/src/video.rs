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

/// A video-rental tape: the poster is the sleeve, the cassette comes out of
/// it with its label and its reels.
fn rental(d: &mut Draw, v: &Video) {
    let ground = ink_of(v, Colour::Blue);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let l = label();

    // The label of the cassette: the episode, or the film.
    let (label_big, label_small) = match v.kind {
        Kind::Episode => (
            match (clean(&v.season), clean(&v.episode)) {
                (Some(s), Some(e)) => format!("S{s} · E{e}"),
                (None, Some(e)) => format!("EPISODE {e}"),
                (Some(s), None) => format!("SERIES {s}"),
                _ => caps(&headline(v)),
            },
            episode_title(v),
        ),
        Kind::Film => (caps(&v.title), None),
    };
    if d.portrait {
        return rental_counter(d, v, ground, &label_big, label_small.as_deref());
    }
    let running = runtime(v);
    let rated = clean(&v.rating).map(|r| format!("RATED {}", caps(&r)));
    let year_line = {
        let parts: Vec<String> = [clean(&v.year), rated, running.clone()]
            .into_iter()
            .flatten()
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    };

    // The tape comes out from behind its sleeve. The headline sits beside
    // the sleeve, above the tape.
    let (sleeve, cassette, head_x, head_w, head_top, head_h, foot_y) = if d.portrait {
        unreachable!("portrait is the rental counter")
    } else {
        let sleeve = Rect::new(60, 60, 620, 930);
        let cassette = Rect::new(470, 400, 1070, 588);
        let hx = sleeve.right() + 40;
        (sleeve, cassette, hx, d.w() - 60 - hx, 90.0, 220.0, 1100)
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

    // The tape first: the sleeve goes in front of it.
    cassette_body(d, cassette, ground, &label_big, label_small.as_deref());

    // The sleeve, in front of the tape: a black case around the poster.
    d.canvas.fill(sleeve, INK);
    let poster = Rect::new(sleeve.x + 18, sleeve.y + 18, sleeve.w - 36, sleeve.h - 36);
    d.art_or_title(v.art.as_ref(), poster, PAPER, &headline(v));
    // The headline beside the sleeve, above the tape.
    let hf = fit_box(
        display(if d.portrait { 150.0 } else { 120.0 }),
        &caps(&headline(v)),
        head_w as f32,
        head_h,
        if d.portrait { 4 } else { 3 },
        0.9,
        56.0,
    );
    let hb = d.lines(&hf, head_x, head_w, head_top, 0.9, Align::Left, fg);
    if let Some(y) = &year_line {
        let (x, w, base) = (head_x, head_w, hb + 70.0);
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

/// Portrait: the rental counter. The box is at the top left with the
/// headline beside it. The tape comes out from behind the box. The rental
/// card under them lists the credits on ruled lines, and a stamp gives the
/// state.
fn rental_counter(d: &mut Draw, v: &Video, ground: Colour, big: &str, small: Option<&str>) {
    let fg = text_on(ground);
    let l = label();
    let m = 60;
    let sleeve = Rect::new(m, m, 516, 756);
    let cassette = Rect::new(400, 590, 740, 407);
    let card = Rect::new(m, 1010, 760, 460);
    let foot_y = 1510;

    // The floor: the service.
    d.canvas.fill(
        Rect::new(0, foot_y, d.w() as u32, (d.h() - foot_y) as u32),
        INK,
    );
    let fb = foot_y as f32 + ((d.h() - foot_y) as f32 + l.cap_height()) / 2.0;
    let (ss, st) = fit_line(l, &caps(&v.service), (d.w() - 2 * m) as f32, 28.0);
    d.line(ss, &st, m, d.w() - 2 * m, fb, Align::Left, PAPER);

    // The tape, then the box in front of it.
    cassette_body(d, cassette, ground, big, small);
    d.canvas.fill(sleeve, INK);
    let poster = Rect::new(sleeve.x + 18, sleeve.y + 18, sleeve.w - 36, sleeve.h - 36);
    d.art_or_title(v.art.as_ref(), poster, PAPER, &headline(v));

    // The headline beside the box, above the tape.
    let hx = sleeve.right() + 44;
    let hw = d.w() - m - hx;
    let hf = fit_box(
        display(150.0),
        &caps(&headline(v)),
        hw as f32,
        (cassette.y - 60 - 90) as f32,
        4,
        0.9,
        56.0,
    );
    d.lines(&hf, hx, hw, 90.0, 0.9, Align::Left, fg);

    // The rental card: a head in one ink, and ruled lines.
    let head_ink = if ground == Colour::Red {
        INK
    } else {
        Colour::Red
    };
    d.canvas.fill(card, PAPER);
    d.canvas.outline(card, 4, INK);
    let head = Rect::new(card.x, card.y, card.w, 70);
    d.canvas.fill(head, head_ink);
    let cx = card.x + 30;
    let cw = card.w as i32 - 60;
    d.line(
        l,
        "RENTAL CARD",
        cx,
        cw,
        head.y as f32 + (head.h as f32 + l.cap_height()) / 2.0,
        Align::Left,
        PAPER,
    );
    let not = || "NOT LISTED".to_string();
    let mut rows: Vec<(&str, String)> = vec![("TITLE", caps(&headline(v)))];
    if v.kind == Kind::Episode {
        let ep = match (clean(&v.season), clean(&v.episode)) {
            (Some(s), Some(e)) => Some(format!("S{s} · E{e}")),
            (None, Some(e)) => Some(format!("E{e}")),
            (Some(s), None) => Some(format!("S{s}")),
            _ => None,
        };
        let ep = match (ep, episode_title(v)) {
            (Some(a), Some(t)) => format!("{a}  {t}"),
            (Some(a), None) => a,
            (None, Some(t)) => t,
            _ => not(),
        };
        rows.push(("EPISODE", ep));
    }
    rows.push(("YEAR", clean(&v.year).unwrap_or_else(not)));
    rows.push((
        "RATED",
        clean(&v.rating).map(|r| caps(&r)).unwrap_or_else(not),
    ));
    rows.push(("RUNTIME", runtime(v).unwrap_or_else(not)));
    let small_l = Style::new(Font::Bold, 28.0).tracked(0.12);
    let vx = cx + 210;
    let vw = card.right() - 30 - vx;
    let pitch = (card.h as f32 - 70.0 - 40.0) / rows.len() as f32;
    for (i, (what, val)) in rows.iter().enumerate() {
        let base = card.y as f32 + 70.0 + 20.0 + pitch * (i as f32 + 0.72);
        d.line(small_l, what, cx, 200, base, Align::Left, INK);
        let (vs, vt) = fit_line(Style::new(Font::Bold, 40.0), val, vw as f32, 28.0);
        d.line(vs, &vt, vx, vw, base, Align::Left, INK);
        d.canvas
            .fill(Rect::new(cx, (base + 16.0) as i32, cw as u32, 2), INK);
    }

    // The stamp: the state, in a box beside the card.
    let stamp_ink = if ground == Colour::Red {
        PAPER
    } else {
        Colour::Red
    };
    let stamp = Rect::new(
        card.right() + 40,
        1300,
        (d.w() - m - card.right() - 40) as u32,
        120,
    );
    d.canvas.outline(stamp, 8, stamp_ink);
    let sx = stamp.x + 16;
    let sw = stamp.w as i32 - 32;
    if v.paused {
        let (ps, pt) = fit_line(display(80.0), "PAUSED", sw as f32, 40.0);
        let b = stamp.y as f32 + (stamp.h as f32 + ps.cap_height()) / 2.0;
        d.line(ps, &pt, sx, sw, b, Align::Centre, stamp_ink);
    } else {
        let b1 = stamp.y as f32 + 22.0 + l.cap_height();
        d.line(l, "NOW", sx, sw, b1, Align::Centre, stamp_ink);
        let (ws, wt) = fit_line(display(64.0), "WATCHING", sw as f32, 36.0);
        d.line(
            ws,
            &wt,
            sx,
            sw,
            stamp.bottom() as f32 - 20.0,
            Align::Centre,
            stamp_ink,
        );
    }
}

/// A VHS cassette seen from the top, as the owner's reference shows it:
/// - a black shell, 1.82 : 1, with the tape door across the far edge (a
///   little wider than the body) and the VHS mark in a box on the door;
/// - one long window band with curved ends, across the middle;
/// - through the left window, the full tape pack; through the right window,
///   the clear plastic, a near-empty pack and its hub;
/// - the label in the centre of the band: a header in the ground ink with
///   the title, and white ruled lines under it;
/// - a plain black area along the near edge.
fn cassette_body(d: &mut Draw, r: Rect, ground: Colour, big: &str, small: Option<&str>) {
    use std::f32::consts::TAU;
    let (x0, y0) = (r.x as f32, r.y as f32);
    let (w, h) = (r.w as f32, r.h as f32);
    let px = |f: f32| x0 + w * f;
    let py = |f: f32| y0 + h * f;

    // The shell: the door part is the full width, the body is a little
    // narrower.
    let inset = (w * 0.012) as i32;
    let door_b = (h * 0.27) as i32;
    d.canvas.fill(Rect::new(r.x, r.y, r.w, door_b as u32), INK);
    d.canvas.fill(
        Rect::new(
            r.x + inset,
            r.y + door_b - 20,
            r.w - 2 * inset as u32,
            r.h - door_b as u32 + 20,
        ),
        INK,
    );
    // The door: a seam along its lower edge, and a recessed panel.
    d.canvas
        .fill(Rect::new(r.x, r.y + door_b - 4, r.w, 4), ground);
    d.canvas.outline(
        Rect::new(
            r.x + (w * 0.02) as i32,
            r.y + (h * 0.1) as i32,
            (w * 0.96) as u32,
            (h * 0.13) as u32,
        ),
        3,
        ground,
    );
    // The VHS mark in a box, at the right of the door.
    let mark = Style::new(Font::Display, (h * 0.06).max(28.0));
    let mw = shape(mark, "VHS").width;
    let mbox = Rect::new(
        (px(0.96) - mw - 24.0) as i32,
        py(0.02) as i32,
        (mw + 24.0) as u32,
        (mark.cap_height() + 20.0) as u32,
    );
    d.canvas.outline(mbox, 3, ground);
    d.line(
        mark,
        "VHS",
        mbox.x,
        mbox.w as i32,
        mbox.y as f32 + 10.0 + mark.cap_height(),
        Align::Centre,
        ground,
    );

    // The window band, with curved ends: the curve is deepest at the
    // middle of the band.
    let (bt, bb) = (py(0.31), py(0.79));
    let cy = (bt + bb) / 2.0;
    let half = (bb - bt) / 2.0;
    let curve = w * 0.035;
    let left_edge = |y: f32, at: f32| at + curve * ((y - cy) / half).powi(2);
    let right_edge = |y: f32, at: f32| at - curve * ((y - cy) / half).powi(2);
    let pack_l = (px(0.25), w * 0.19);
    let pack_r = (px(0.75), w * 0.1);
    let hub = w * 0.06;
    // Six spokes: the hub is white, with black spokes.
    let spoke = |cx: f32, x: f32, y: f32| -> bool {
        let a = (y - cy).atan2(x - cx).rem_euclid(TAU / 6.0);
        !(0.12..=TAU / 6.0 - 0.12).contains(&a)
    };
    for y in bt as i32..bb as i32 {
        let yf = y as f32;
        let l0 = left_edge(yf, px(0.02));
        let r1 = right_edge(yf, px(0.98));
        for x in l0 as i32..r1 as i32 {
            let xf = x as f32;
            let rim = xf < l0 + 4.0 || xf > r1 - 4.0 || yf < bt + 4.0 || yf > bb - 5.0;
            let inner = yf > bt + 14.0 && yf < bb - 14.0;
            let in_left = inner && xf > left_edge(yf, px(0.035)) && xf < px(0.255);
            let in_right = inner && xf > px(0.745) && xf < right_edge(yf, px(0.965));
            let c = if rim {
                ground
            } else if in_left || in_right {
                let (cx, rad) = if in_left { pack_l } else { pack_r };
                let dist = ((xf - cx).powi(2) + (yf - cy).powi(2)).sqrt();
                if dist < hub * 0.32 {
                    INK
                } else if dist < hub {
                    if dist > hub - 5.0 || spoke(cx, xf, yf) {
                        INK
                    } else {
                        PAPER
                    }
                } else if dist < rad {
                    INK
                } else {
                    PAPER
                }
            } else {
                INK
            };
            d.canvas.set(x, y, c);
        }
    }
    // The tape, from the pack to the guide at the right.
    let (t0, t1) = (bt + 16.0, bb - 16.0);
    let mut y = t0;
    while y < t1 {
        let x = px(0.86) + (y - t0) * 0.25;
        if x < right_edge(y, px(0.965)) && x > px(0.745) {
            d.canvas.fill(Rect::new(x as i32, y as i32, 3, 1), INK);
        }
        y += 1.0;
    }

    // The label.
    let lab = Rect::new(
        px(0.275) as i32,
        (bt + 14.0) as i32,
        (w * 0.45) as u32,
        (bb - bt - 28.0) as u32,
    );
    d.canvas.fill(lab.grow(8), INK);
    d.canvas.fill(lab, PAPER);
    let head = Rect::new(lab.x, lab.y, lab.w, (lab.h as f32 * 0.32) as u32);
    d.canvas.fill(head, ground);
    let tx = lab.x + 24;
    let tw = lab.w as i32 - 48;
    let (bs, bigt) = fit_line(display(head.h as f32 * 0.7), big, tw as f32, 32.0);
    let base = head.y as f32 + (head.h as f32 + bs.cap_height()) / 2.0;
    d.line(bs, &bigt, tx, tw, base, Align::Left, text_on(ground));
    // Ruled lines, with the episode title on the first one.
    let body = lab.h as f32 - head.h as f32;
    let pitch = (body / 3.4).max(46.0);
    let rules = ((body / pitch - 0.3) as i32).clamp(1, 3);
    for i in 1..=rules {
        let y = head.bottom() as f32 + pitch * i as f32;
        d.canvas.fill(Rect::new(tx, y as i32, tw as u32, 2), INK);
    }
    if let Some(sm) = small {
        let (ss, st) = fit_line(
            Style::new(Font::Bold, (pitch * 0.62).clamp(30.0, 44.0)),
            sm,
            tw as f32,
            28.0,
        );
        d.line(
            ss,
            &st,
            tx,
            tw,
            head.bottom() as f32 + pitch - 10.0,
            Align::Left,
            INK,
        );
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

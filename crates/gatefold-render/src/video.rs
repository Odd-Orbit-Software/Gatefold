//! Now-playing scenes for films and TV episodes.
//!
//! Three layouts, each in landscape and portrait. All three show the full
//! poster (the series poster for an episode):
//!
//! - **Tube**: a portable television in a room, traced from the mockup,
//!   with the poster on its screen. The show or the film is the headline.
//!   A yellow box gives the series and the episode. A row gives the
//!   episode title, the year, the runtime and the rating.
//! - **OneSheet**: a lobby one-sheet. The poster is in a lightbox with a
//!   row of bulbs, in perspective, on a wall of one ink from the poster.
//!   A plate under it shows the state. The title and a billing block are
//!   beside it on a white panel.
//! - **Rental**: a video-rental tape, in perspective. The slipcase stands
//!   at the left: the poster is its front, and the spine has the title and
//!   a price sticker. The cassette lies in front of it, with its reels, its
//!   labels and its door.
//!
//! The rules of the music layouts apply: no account names, no grey text, constant
//! slots, states in words, text as solid pixels at 28 px or more. There is no
//! "ends at" time: a pause would make it wrong, and a correction would cost a
//! refresh.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::RgbImage;

use crate::Orientation;
use crate::canvas::{Canvas, Rect};
use crate::cassette::{Face, flat, turned};
use crate::ink::{self, text_on};
use crate::nowplaying::{Align, ArtTone, Draw};
use crate::shapes;
use crate::text::{Fitted, Font, Style, caps, fit_box, fit_line, shape};
use crate::{Fit, fit as fit_image, tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Film,
    Episode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Tube,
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
    if crate::is_small(profile) {
        // The small layouts have the spirit of the 13.3" layouts, but
        // they are not copies at a smaller scale.
        match layout {
            Layout::Tube => crate::small_video::tube(&mut d, v),
            Layout::OneSheet => crate::small_films::one_sheet(&mut d, v),
            Layout::Rental => crate::small_films::rental(&mut d, v),
        }
        return d.canvas.into_frame(orientation);
    }
    match layout {
        Layout::Tube => tube(&mut d, v),
        Layout::OneSheet => one_sheet(&mut d, v),
        Layout::Rental => rental(&mut d, v),
    }
    d.canvas.into_frame(orientation)
}

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.005)
}

pub(crate) fn clean(v: &Option<String>) -> Option<String> {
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
pub(crate) fn runtime(v: &Video) -> Option<String> {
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
pub(crate) fn headline(v: &Video) -> String {
    match v.kind {
        Kind::Episode => clean(&v.show).unwrap_or_else(|| v.title.clone()),
        Kind::Film => v.title.clone(),
    }
}

/// The episode title, when the headline is the show.
pub(crate) fn episode_title(v: &Video) -> Option<String> {
    (v.kind == Kind::Episode && clean(&v.show).is_some())
        .then(|| v.title.trim().to_string())
        .filter(|t| !t.is_empty())
}

pub(crate) fn state(v: &Video, playing: &'static str) -> &'static str {
    if v.paused { "PAUSED" } else { playing }
}

// ---------------------------------------------------------------------- Tube

/// The television of the layout, traced from the mockup: the rings of each
/// colour, in the pixels of the mockup × 32. `scripts/trace-art.py` makes
/// the file.
static TV: &[u8] = include_bytes!("../art/tv.bin");

/// What a layer of the traced television is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// All of the television: the lines are what the colours leave.
    Body,
    Screen,
    White,
    Blue,
    Navy,
    Red,
}

/// Closed lines of a traced drawing, in the pixels of the mockup.
type Rings = Vec<Vec<(f32, f32)>>;

/// The layers of a traced drawing, in the order to paint them. Each layer
/// is a list of rings. A point is inside if an odd number of rings contain
/// it.
fn traced(data: &[u8]) -> Vec<(Part, Rings)> {
    let at = std::cell::Cell::new(0usize);
    let word = |n: usize| {
        let i = at.get();
        at.set(i + n);
        data[i..i + n]
            .iter()
            .rev()
            .fold(0u32, |a, b| (a << 8) | *b as u32)
    };
    let mut layers = Vec::new();
    while at.get() < data.len() {
        let part = match word(1) {
            0 => Part::Body,
            1 => Part::Screen,
            2 => Part::White,
            3 => Part::Blue,
            4 => Part::Navy,
            _ => Part::Red,
        };
        let rings = (0..word(2))
            .map(|_| {
                (0..word(2))
                    .map(|_| {
                        let x = word(2) as f32 / 32.0;
                        (x, word(2) as f32 / 32.0)
                    })
                    .collect()
            })
            .collect();
        layers.push((part, rings));
    }
    layers
}

/// The width and the height of the tube, in the pixels of the mockup.
pub(crate) const TUBE: (f32, f32) = (285.0, 265.0);
/// The straight part of the cabinet, between the corners of the tube. The
/// set becomes wider there.
const STRAIGHT: (f32, f32) = (250.0, 425.0);
/// All that is above this line is the aerial. It keeps its shape.
const AERIAL: f32 = 289.0;

/// Where the television is, and how much wider than the mockup it is.
#[derive(Clone, Copy)]
pub(crate) struct Set {
    pub(crate) pl: Place,
    /// Pixels of the mockup added to the width.
    pub(crate) extra: f32,
}

impl Set {
    /// The set for a picture: wider for a wide picture, to 16 : 9.
    fn extra_for(art: Option<&RgbImage>) -> f32 {
        let shape = art.map_or(0.0, |a| a.width() as f32 / a.height() as f32);
        (shape.min(16.0 / 9.0) * TUBE.1 - TUBE.0).max(0.0)
    }

    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        let (a, b) = STRAIGHT;
        let x = if x >= b || (y < AERIAL && x > a) {
            x + self.extra
        } else if x > a {
            a + (x - a) * (b - a + self.extra) / (b - a)
        } else {
            x
        };
        self.pl.p(x, y)
    }
}

/// Fill the rings of a layer. Pixel centres decide.
fn fill_rings(rings: &[Vec<(f32, f32)>], set: Set, mut paint: impl FnMut(i32, i32)) {
    let rings: Vec<Vec<(f32, f32)>> = rings
        .iter()
        .map(|r| r.iter().map(|q| set.p(q.0, q.1)).collect())
        .collect();
    let ys = rings.iter().flatten().map(|q| q.1);
    let y0 = ys.clone().fold(f32::MAX, f32::min).floor() as i32;
    let y1 = ys.fold(f32::MIN, f32::max).ceil() as i32;
    let mut xs: Vec<f32> = Vec::new();
    for y in y0..=y1 {
        let yc = y as f32 + 0.5;
        xs.clear();
        for r in &rings {
            for i in 0..r.len() {
                let (a, b) = (r[i], r[(i + 1) % r.len()]);
                if (a.1 <= yc) != (b.1 <= yc) {
                    xs.push(a.0 + (yc - a.1) * (b.0 - a.0) / (b.1 - a.1));
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            let (xa, xb) = (
                (pair[0] - 0.5).ceil() as i32,
                (pair[1] - 0.5).floor() as i32,
            );
            for x in xa..=xb {
                paint(x, y);
            }
        }
    }
}

/// The portable television, with the poster on its screen. The stripe on
/// its side is the floor in the shine of the case, so it has the ink of
/// the floor.
pub(crate) fn television(d: &mut Draw, v: &Video, set: Set, floor: Colour) {
    for (part, rings) in traced(TV) {
        if part == Part::Screen {
            // The picture, in the shape of the tube.
            let pts = rings.iter().flatten().map(|q| set.p(q.0, q.1));
            let x0 = pts.clone().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
            let x1 = pts.clone().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
            let y0 = pts.clone().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
            let y1 = pts.map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
            let (w, h) = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
            let mut f = flat(d, w, h);
            f.art_or_title(v.art.as_ref(), Rect::new(0, 0, w, h), PAPER, &headline(v));
            fill_rings(&rings, set, |x, y| {
                if let Some(c) = f.canvas.get(x - x0, y - y0).and_then(Colour::from_code) {
                    d.canvas.set(x, y, c);
                }
            });
            continue;
        }
        fill_rings(&rings, set, |x, y| {
            let c = match part {
                Part::White => PAPER,
                Part::Blue => Colour::Blue,
                Part::Red => floor,
                // The side of the set, in shade: dark blue.
                Part::Navy if (x + y) % 2 == 0 => Colour::Blue,
                _ => INK,
            };
            d.canvas.set(x, y, c);
        });
    }
}

/// A title in tall capitals that fills `hmax`: the capitals become taller,
/// to a limit. Returns the bottom.
fn tall_title(d: &mut Draw, text: &str, x: i32, w: i32, top: i32, hmax: f32, lines: usize) -> i32 {
    let tf = fit_box(
        display(260.0),
        &caps(text),
        w as f32,
        hmax / TALL,
        lines,
        0.9,
        56.0,
    );
    let n = tf.lines.len() as f32;
    let natural = tf.style.cap_height().ceil();
    let stretch = (hmax / (natural * (n + 0.21 * (n - 1.0)))).clamp(TALL, 2.3);
    let gap = (natural * stretch * 0.21) as i32;
    d.tall_block(&tf, x, w, top, stretch, gap, Align::Left, INK)
}

/// A box with a black outline and a hard shadow, with one line of tall
/// capitals in it. Returns its box.
fn shadow_box(d: &mut Draw, text: &str, x: i32, y: i32, h: i32, max_w: i32, fill: Colour) -> Rect {
    let cap = h as f32 * 0.5;
    let (st, t) = fit_line(
        with_cap(Font::Display, cap / 1.4),
        text,
        (max_w - 44) as f32,
        20.0,
    );
    let w = shape(st, &t).width as i32 + 44;
    let b = Rect::new(x, y, w as u32, h as u32);
    d.canvas.fill(b.offset(7, 7), INK);
    d.canvas.fill(b, INK);
    d.canvas.fill(b.grow(-5), fill);
    let ink = if fill == Colour::Yellow { INK } else { PAPER };
    let f = Fitted {
        style: st,
        lines: vec![t],
    };
    let tall = (st.cap_height().ceil() * 1.4) as i32;
    d.tall_block(
        &f,
        x + 22,
        w - 44,
        y + (h - tall) / 2,
        1.4,
        0,
        Align::Left,
        ink,
    );
    b
}

/// A portable television in a room, with the poster on its screen. The
/// show or the film is very large beside it. A yellow box shows the series
/// and the episode.
fn tube(d: &mut Draw, v: &Video) {
    let (w, h) = (d.w(), d.h());
    let portrait = d.portrait;
    // A wide picture has a wide set, and the set is a little smaller.
    let extra = Set::extra_for(v.art.as_ref());
    let wide = extra / (16.0 / 9.0 * TUBE.1 - TUBE.0);
    let (k, left, floor) = if portrait {
        let k = 1.75 - 0.2 * wide;
        (k, 600.0 - k * (515.0 + extra) / 2.0, 1013.0)
    } else {
        (1.44 - 0.14 * wide, 65.0, 861.0)
    };
    let pl = Place {
        k,
        ox: left - 90.0 * k,
        oy: floor - 628.0 * k,
    };
    let set = Set { pl, extra };
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    let floor_y = pl.p(0.0, 628.0).1 as i32;
    let floor_end = if portrait { 1150 } else { h };
    d.canvas.fill(
        Rect::new(0, floor_y, w as u32, (floor_end - floor_y) as u32),
        Colour::Red,
    );
    d.canvas.fill(Rect::new(0, floor_y - 2, w as u32, 4), INK);
    if portrait {
        d.canvas.fill(Rect::new(0, floor_end - 2, w as u32, 4), INK);
    }
    television(d, v, set, Colour::Red);

    // The state and the service, on two chips at the top right.
    let ts = Style::new(Font::Bold, 28.0).tracked(0.18);
    let (ss, st) = fit_line(ts, &caps(&v.service), 380.0, 28.0);
    let sw = (shape(ss, &st).width - ss.px * ss.tracking) as i32 + 40;
    let state = state(v, "NOW WATCHING");
    let nw = (shape(ts, state).width - ts.px * ts.tracking) as i32 + 40;
    let (cy, ch) = (if portrait { 40 } else { 46 }, 56);
    let right = w - 40;
    let service = Rect::new(right - sw, cy, sw as u32, ch as u32);
    d.canvas.fill(service, INK);
    let base = cy as f32 + (ch as f32 + ts.cap_height()) / 2.0;
    shape(ss, &st).draw(&mut d.canvas, service.x as f32 + 20.0, base, PAPER);
    let now = Rect::new(service.x - nw, cy, nw as u32 + 4, ch as u32);
    d.canvas.fill(now, PAPER);
    d.canvas.outline(now, 4, INK);
    shape(ts, state).draw(&mut d.canvas, now.x as f32 + 20.0, base, INK);

    // The title, the box with the series and the episode, and the facts.
    let (x, cw, top, hmax, lines) = if portrait {
        (60, w - 120, 1190, 180.0, 2)
    } else {
        let x = set.p(635.0, 310.0).0 as i32;
        let cw = w - 60 - x;
        let lines = if extra > 60.0 { 3 } else { 2 };
        // An episode in a narrow column has two rows under its box, thus
        // the text starts higher and the title has less height.
        if cw < 700 && episode_title(v).is_some() {
            (x, cw, 370, 209.0, lines)
        } else {
            (x, cw, 404, 209.0 + 60.0 * (lines - 2) as f32, lines)
        }
    };
    let stacked = !portrait && cw < 700;
    let tb = tall_title(d, &headline(v), x, cw, top, hmax, lines);
    let mut y = tb + 30;
    let boxed = match (clean(&v.season), clean(&v.episode)) {
        (Some(s), Some(e)) => Some(format!("SERIES {s} · EPISODE {e}")),
        (None, Some(e)) => Some(format!("EPISODE {e}")),
        (Some(s), None) => Some(format!("SERIES {s}")),
        _ => None,
    };
    if let Some(text) = boxed {
        let b = shadow_box(d, &text, x - 6, y, 80, cw, Colour::Yellow);
        y = b.bottom() + if stacked { 30 } else { 46 };
    } else {
        y += 10;
    }
    // One row: the episode title at the left, then the year, the runtime
    // and the rating.
    let row_h = 56;
    let facts: Vec<String> = [clean(&v.year), runtime(v)].into_iter().flatten().collect();
    let facts = facts.join(" · ");
    let rating = clean(&v.rating).map(|r| caps(&r));
    let fs = with_cap(Font::Display, 44.0 / 1.4);
    let line = |d: &mut Draw, st: Style, t: &str, x: i32, y: i32, w: i32| {
        let f = Fitted {
            style: st,
            lines: vec![t.to_string()],
        };
        let tall = (st.cap_height().ceil() * 1.4) as i32;
        d.tall_block(&f, x, w, y + (row_h - tall) / 2, 1.4, 0, Align::Left, INK);
    };
    let facts_w = if facts.is_empty() {
        0
    } else {
        shape(fs, &facts).width as i32
    };
    let rating_w = rating.as_ref().map_or(0, |r| {
        shape(with_cap(Font::Bold, 26.0), r).width as i32 + 28
    });
    let tail = facts_w + rating_w + if facts_w > 0 && rating_w > 0 { 18 } else { 0 };
    let mut fx = x;
    if let Some(t) = episode_title(v) {
        // In a narrow column, the episode title has its own row.
        let room = if stacked {
            cw
        } else {
            (cw - tail - 44).max(160)
        };
        let (st, t) = fit_line(fs, &caps(&t), room as f32, 22.0);
        line(d, st, &t, x, y, room);
        if stacked {
            y += row_h + 6;
        } else {
            fx = x + shape(st, &t).width as i32 + 44;
        }
    }
    if facts_w > 0 {
        line(d, fs, &facts, fx, y, facts_w + 4);
        fx += facts_w + 18;
    }
    if let Some(r) = &rating {
        let st = with_cap(Font::Bold, 26.0);
        let b = Rect::new(fx, y, rating_w as u32, row_h as u32);
        d.canvas.fill(b.offset(5, 5), INK);
        d.canvas.fill(b, Colour::Red);
        d.line(
            st,
            r,
            b.x,
            b.w as i32,
            y as f32 + (row_h as f32 + st.cap_height()) / 2.0,
            Align::Centre,
            PAPER,
        );
    }
}

// ----------------------------------------------------------------- One-sheet

/// A poster case in a cinema lobby: a deep black lightbox on the wall, in
/// perspective, with a row of bulbs around the poster and a plate with the
/// state under it. The corners are traced from the mockup.
fn lightbox(d: &mut Draw, v: &Video, pl: Place) {
    let g = pl.k;
    let u = |x: f32| (x * g).round() as i32;
    let dots = |d: &mut Draw, face: &Face, part: &Canvas| {
        face.paint_with(d, part, |x, y, c| {
            Some(if c == DOTS { shapes::moulding(x, y) } else { c })
        });
    };
    let edges = |d: &mut Draw, q: [(f32, f32); 4]| {
        for i in 0..4 {
            shapes::line(&mut d.canvas, q[i], q[(i + 1) % 4], 4.0, INK);
        }
    };

    // The plate under the case: a black side and a dotted front with the
    // state on a black label.
    let plate_side = pl.quad([
        (247.0, 703.0),
        (292.0, 698.0),
        (290.0, 763.0),
        (247.0, 742.0),
    ]);
    shapes::polygon(&mut d.canvas, &plate_side, |_, _| INK);
    let plate_q = pl.quad([
        (292.0, 698.0),
        (558.0, 668.0),
        (558.0, 727.0),
        (290.0, 763.0),
    ]);
    let (pw, ph) = (u(266.0), u(64.0));
    let plate = Face::new(plate_q, pw as f32, ph as f32);
    let mut f = flat(d, pw as u32, ph as u32);
    f.canvas.fill(Rect::new(0, 0, pw as u32, ph as u32), DOTS);
    let name = Rect::new(u(13.0), u(15.0), u(238.0) as u32, u(32.0) as u32);
    f.canvas.fill(name, INK);
    let st = with_cap(Font::Bold, 13.0 * g).tracked(0.22);
    let (st, text) = fit_line(st, state(v, "NOW SHOWING"), name.w as f32 - 16.0, 16.0);
    let tw = shape(st, &text).width - st.px * st.tracking;
    shape(st, &text).draw(
        &mut f.canvas,
        name.x as f32 + (name.w as f32 - tw) / 2.0,
        name.y as f32 + (name.h as f32 + st.cap_height()) / 2.0,
        PAPER,
    );
    dots(d, &plate, &f.canvas);
    edges(d, plate_q);

    // The case: the black side, the dotted top, the front.
    let side = pl.quad([
        (170.0, 158.0),
        (232.0, 190.0),
        (233.0, 705.0),
        (170.0, 672.0),
    ]);
    shapes::polygon(&mut d.canvas, &side, |_, _| INK);
    let lid = pl.quad([
        (170.0, 158.0),
        (562.0, 125.0),
        (625.0, 160.0),
        (232.0, 190.0),
    ]);
    shapes::polygon(&mut d.canvas, &lid, shapes::moulding);
    edges(d, lid);
    let front_q = pl.quad([
        (232.0, 190.0),
        (625.0, 160.0),
        (625.0, 657.0),
        (233.0, 705.0),
    ]);
    let (fw, fh) = (u(392.0), u(500.0));
    let front = Face::new(front_q, fw as f32, fh as f32);
    let mut f = flat(d, fw as u32, fh as u32);
    // The bulbs: nine across, twelve down.
    let mut bulbs: Vec<(f32, f32)> = Vec::new();
    for i in 0..9 {
        let x = 18.0 + 356.0 * i as f32 / 8.0;
        bulbs.push((x, 18.0));
        bulbs.push((x, 482.0));
    }
    for i in 1..11 {
        let y = 18.0 + 464.0 * i as f32 / 11.0;
        bulbs.push((18.0, y));
        bulbs.push((374.0, y));
    }
    fill_with(&mut f.canvas, g, |x, y| {
        if let Some(b) = bulbs.iter().find(|b| near(x, y, b.0, b.1, 11.5)) {
            return Some(if near(x, y, b.0, b.1, 8.5) {
                Colour::Yellow
            } else {
                INK
            });
        }
        Some(if rr(x, y, 36.0, 35.0, 347.0, 452.0, 0.0) {
            PAPER
        } else if rr(x, y, 33.0, 32.0, 360.0, 464.0, 0.0) {
            INK
        } else {
            DOTS
        })
    });
    let poster = Rect::new(u(46.0), u(45.0), u(291.0) as u32, u(397.0) as u32);
    if v.art.is_none() {
        f.art_or_title(None, poster, PAPER, &headline(v));
        f.canvas.outline(poster, 3, INK);
    }
    dots(d, &front, &f.canvas);
    if let Some(art) = v.art.as_ref() {
        let mut img = fit_image(art, poster.w, poster.h, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        front.part(poster).paint_photo(d, &img);
    }
    edges(d, front_q);
}

/// The rating in a box with a black outline.
fn rating_box(d: &mut Draw, r: &str, x: i32, y: i32, h: i32) -> i32 {
    let (s, t) = fit_line(with_cap(Font::Bold, h as f32 * 0.42), r, 260.0, 28.0);
    let w = shape(s, &t).width as i32 + 40;
    let b = Rect::new(x, y, w as u32, h as u32);
    d.canvas.outline(b, 5, INK);
    d.line(
        s,
        &t,
        x,
        w,
        y as f32 + (h as f32 + s.cap_height()) / 2.0,
        Align::Centre,
        INK,
    );
    w
}

/// A lobby one-sheet: the poster in a lightbox on a wall of one ink from
/// the poster. The title and the billing are on a white panel. The floor
/// is a band of a second ink.
fn one_sheet(d: &mut Draw, v: &Video) {
    let wall = ink_of(v, Colour::Blue);
    let floor = if wall == Colour::Red {
        Colour::Blue
    } else {
        Colour::Red
    };
    let (w, h) = (d.w(), d.h());
    let portrait = d.portrait;
    let pl = if portrait {
        Place {
            k: 1.5,
            ox: 4.0,
            oy: -78.0,
        }
    } else {
        Place {
            k: 1.65,
            ox: -190.0,
            oy: -124.0,
        }
    };
    let floor_y = pl.p(0.0, 632.0).1 as i32;
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), wall);
    // The white panel for the text, and the floor.
    let panel = if portrait {
        Rect::new(0, 1110, w as u32, (h - 1110) as u32)
    } else {
        let x = pl.p(560.0, 0.0).0 as i32;
        Rect::new(x, 0, (w - x) as u32, floor_y as u32)
    };
    let floor_h = if portrait {
        1110 - floor_y
    } else {
        h - floor_y
    };
    d.canvas
        .fill(Rect::new(0, floor_y, w as u32, floor_h as u32), floor);
    d.canvas.fill(panel, PAPER);
    d.canvas.fill(Rect::new(0, floor_y - 2, w as u32, 4), INK);
    if portrait {
        d.canvas.fill(Rect::new(0, 1108, w as u32, 4), INK);
    } else {
        d.canvas
            .fill(Rect::new(panel.x - 2, 0, 4, floor_y as u32), INK);
    }

    // The service, on a black chip in the top right corner.
    let ts = Style::new(Font::Bold, 30.0).tracked(0.2);
    let (ts, tt) = fit_line(ts, &caps(&v.service), 420.0, 28.0);
    let tw = shape(ts, &tt).width - ts.px * ts.tracking;
    let chip = Rect::new(w - tw as i32 - 56, 0, tw as u32 + 56, 62);
    d.canvas.fill(chip, INK);
    shape(ts, &tt).draw(
        &mut d.canvas,
        chip.x as f32 + 28.0,
        (62.0 + ts.cap_height()) / 2.0,
        PAPER,
    );

    // The title, the episode, and the billing: year, runtime, rating.
    let has_ep = has_episode_line(v);
    let (x, cw, top, hmax, lines, facts_top) = if portrait {
        (
            60,
            w - 120,
            1150,
            if has_ep { 150.0 } else { 250.0 },
            2,
            1490,
        )
    } else {
        let x = pl.p(665.0, 0.0).0 as i32;
        (
            x,
            w - 66 - x,
            272,
            if has_ep { 330.0 } else { 487.0 },
            3,
            803,
        )
    };
    let tb = tall_title(d, &headline(v), x, cw, top, hmax, lines);
    episode_lines(d, v, x, cw, tb as f32 + 34.0, INK);
    let facts: Vec<String> = [clean(&v.year), runtime(v)].into_iter().flatten().collect();
    let rating = clean(&v.rating).map(|r| caps(&r));
    let box_h = if portrait { 72 } else { 78 };
    let mut fx = x;
    if !facts.is_empty() {
        let room = cw as f32 - if rating.is_some() { 190.0 } else { 0.0 };
        let (fs, ft) = fit_line(
            with_cap(Font::Display, box_h as f32 * 0.88 / 1.4),
            &facts.join(" · "),
            room,
            20.0,
        );
        let fw = shape(fs, &ft).width as i32;
        let ff = Fitted {
            style: fs,
            lines: vec![ft],
        };
        let fcap = (fs.cap_height().ceil() * 1.4) as i32;
        d.tall_block(
            &ff,
            x,
            cw,
            facts_top + (box_h - fcap) / 2,
            1.4,
            0,
            Align::Left,
            INK,
        );
        fx = x + fw + 30;
    }
    if let Some(r) = &rating {
        rating_box(d, r, fx, facts_top, box_h);
    }

    lightbox(d, v, pl);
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

// -------------------------------------------------------------------- Rental

/// Inks of a flat drawing that stand for something else on the panel.
const CLEAR: Colour = Colour::Green;
const DOTS: Colour = Colour::Red;
const TONE: Colour = Colour::Yellow;
const GREY: Colour = Colour::Blue;

/// The moulded black plastic of the cassette: white dots on black.
fn stipple(x: i32, y: i32) -> Colour {
    let (a, b) = (x.rem_euclid(8), y.rem_euclid(8));
    if (a < 3 && b < 3) || ((4..7).contains(&a) && (4..7).contains(&b)) {
        PAPER
    } else {
        INK
    }
}

/// The shaded side of the tape pack: a coarse half tone.
fn half_tone(x: i32, y: i32) -> Colour {
    if (x.rem_euclid(4) < 2) ^ (y.rem_euclid(4) < 2) {
        PAPER
    } else {
        INK
    }
}

/// Copy a flat drawing of a cassette part onto a face. The key inks become
/// the patterns of the plastic, in panel pixels, so that the patterns stay
/// even on a turned face.
fn lay(d: &mut Draw, face: &Face, part: &Canvas) {
    face.paint_with(d, part, |x, y, c| match c {
        CLEAR => None,
        DOTS => Some(stipple(x, y)),
        TONE => Some(half_tone(x, y)),
        GREY => Some(shapes::moulding(x, y)),
        c => Some(c),
    });
}

/// Copy a flat drawing onto a face, but not its green pixels.
fn lay_over(d: &mut Draw, face: &Face, part: &Canvas) {
    face.paint_with(d, part, |_, _, c| (c != CLEAR).then_some(c));
}

/// A line through points of a face, drawn on the panel with a constant
/// width.
fn trace(d: &mut Draw, face: &Face, pts: &[(f32, f32)], t: f32, c: Colour) {
    for w in pts.windows(2) {
        shapes::line(
            &mut d.canvas,
            face.at(w[0].0, w[0].1),
            face.at(w[1].0, w[1].1),
            t,
            c,
        );
    }
}

/// A style of `font` with capitals `cap` px tall.
pub(crate) fn with_cap(font: Font, cap: f32) -> Style {
    let s = Style::new(font, 100.0);
    Style::new(font, (100.0 * cap / s.cap_height()).max(8.0))
}

/// How much taller the capitals of the layout are than the capitals of the
/// display font: the lettering of a video sleeve is tall and narrow.
const TALL: f32 = 1.75;

/// One line of tall capitals, `cap` px tall on the baseline `base`. The
/// line becomes smaller to fit `w`.
#[allow(clippy::too_many_arguments)]
fn tall_text(d: &mut Draw, text: &str, x: i32, w: i32, base: f32, cap: f32, a: Align, c: Colour) {
    let (style, text) = fit_line(with_cap(Font::Display, cap / TALL), text, w as f32, 20.0);
    let top = base - (style.cap_height().ceil() * TALL).floor();
    let f = Fitted {
        style,
        lines: vec![text],
    };
    d.tall_block(&f, x, w, top as i32, TALL, 0, a, c);
}

/// Is (x, y) in the round rect from (x0, y0) to (x1, y1)?
fn rr(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, rad: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + rad, x1 - rad);
    let cy = y.clamp(y0 + rad, y1 - rad);
    (x - cx).powi(2) + (y - cy).powi(2) <= rad * rad
}

/// Give each pixel of a flat drawing the ink that `ink` gives for its
/// point. The points are in the units of the traced drawing: `g` panel
/// pixels to one unit.
fn fill_with(c: &mut Canvas, g: f32, ink: impl Fn(f32, f32) -> Option<Colour>) {
    for y in 0..c.height() as i32 {
        for x in 0..c.width() as i32 {
            if let Some(k) = ink((x as f32 + 0.5) / g, (y as f32 + 0.5) / g) {
                c.set(x, y, k);
            }
        }
    }
}

/// The hub of a reel around (cx, cy): the spindle hole, the white hub, its
/// teeth and the ring of the flange. `s` is the size (1.0 is 98 units).
fn hub(x: f32, y: f32, cx: f32, cy: f32, s: f32) -> Option<Colour> {
    let (dx, dy) = (x - cx, y - cy);
    let r = (dx * dx + dy * dy).sqrt() / s;
    Some(if r < 20.0 {
        INK
    } else if r < 72.0 {
        PAPER
    } else if r < 83.0 {
        let turn = dy.atan2(dx) / std::f32::consts::TAU * 12.0;
        if turn.rem_euclid(1.0) < 0.5 {
            INK
        } else {
            PAPER
        }
    } else if r < 93.0 {
        INK
    } else if r < 98.0 {
        PAPER
    } else {
        return None;
    })
}

fn near(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) < r * r
}

fn in_left(x: f32, y: f32) -> bool {
    // The corner at the door is cut more than the other.
    let bow = if y < 338.0 { 55.0 } else { 10.0 };
    rr(x, y, 37.0, 192.0, 293.0, 485.0, 14.0) && x >= 37.0 + bow * ((y - 338.0) / 146.0).powi(2)
}

fn in_right(x: f32, y: f32) -> bool {
    rr(x, y, 858.0, 192.0, 1105.0, 482.0, 12.0)
        && x <= 1105.0 - 55.0 * ((y - 337.0) / 145.0).powi(2)
}

/// Is (x, y) in the shape, or less than `t` from it?
fn about(inside: fn(f32, f32) -> bool, x: f32, y: f32, t: f32) -> bool {
    let k = t * 0.7;
    [
        (0.0, 0.0),
        (t, 0.0),
        (-t, 0.0),
        (0.0, t),
        (0.0, -t),
        (k, k),
        (k, -k),
        (-k, k),
        (-k, -k),
    ]
    .iter()
    .any(|(dx, dy)| inside(x + dx, y + dy))
}

/// Is (x, y) on the white line around the inside of the shape?
fn on_edge(inside: fn(f32, f32) -> bool, x: f32, y: f32) -> bool {
    let t = 5.0;
    !(inside(x - t, y) && inside(x + t, y) && inside(x, y - t) && inside(x, y + t))
}

/// The left window of the cassette: the full reel. The pack of tape has a
/// shaded side, so that it has depth.
fn left_window(x: f32, y: f32) -> Option<Colour> {
    if !in_left(x, y) {
        return None;
    }
    if on_edge(in_left, x, y) {
        return Some(PAPER);
    }
    if let Some(c) = hub(x, y, 287.0, 342.0, 1.0) {
        return Some(c);
    }
    // The pack, and its straight edge to the door.
    if near(x, y, 287.0, 342.0, 208.0) || (y < 257.0 && x > 100.0 + (257.0 - y) * 1.117) {
        let dot = [100.0, 133.0, 165.0]
            .iter()
            .any(|dx| near(x, y, *dx, 343.0, 4.5));
        return Some(if dot { PAPER } else { INK });
    }
    // The side of the pack, in shade: the pack again, lower on the panel.
    let (sx, sy) = (x + 43.0, y - 42.0);
    if near(sx, sy, 287.0, 342.0, 208.0) || (sy < 257.0 && sx > 100.0 + (257.0 - sy) * 1.117) {
        return Some(TONE);
    }
    // The tape that goes from the pack to the door.
    let k = (y - 197.0) / 63.0;
    if x > 88.0 - 21.0 * k && x < 113.0 - 13.0 * k {
        return Some(INK);
    }
    Some(PAPER)
}

/// The right window: the near-empty reel, and the dark of the shell behind
/// it.
fn right_window(x: f32, y: f32) -> Option<Colour> {
    if !in_right(x, y) {
        return None;
    }
    if on_edge(in_right, x, y) {
        return Some(PAPER);
    }
    if let Some(c) = hub(x, y, 862.0, 347.0, 0.78) {
        return Some(c);
    }
    if near(x, y, 862.0, 347.0, 112.0) {
        return Some(INK);
    }
    // The tape up from the pack, and down to the corner.
    if (947.0..973.0).contains(&x) && y < 347.0 {
        return Some(INK);
    }
    if y > 390.0 && x < 970.0 - (y - 390.0) * (80.0 / 83.0) {
        return Some(INK);
    }
    // The dark at the right, behind a curve.
    let curve = [
        (192.0, 985.0),
        (203.0, 996.0),
        (293.0, 1045.0),
        (367.0, 1066.0),
        (420.0, 1062.0),
        (482.0, 1040.0),
    ];
    let edge = curve
        .windows(2)
        .find(|w| y >= w[0].0 && y <= w[1].0)
        .map(|w| w[0].1 + (w[1].1 - w[0].1) * (y - w[0].0) / (w[1].0 - w[0].0))
        .unwrap_or(1030.0);
    if x > edge {
        let dot = near(x, y, 1076.0, 337.0, 4.0) || near(x, y, 1090.0, 337.0, 4.0);
        return Some(if dot { PAPER } else { INK });
    }
    Some(if near(x, y, 988.0, 337.0, 4.5) {
        INK
    } else {
        PAPER
    })
}

/// The top of the cassette, flat, in the units of the traced drawing
/// (1140 × 600).
fn shell_top(x: f32, y: f32) -> Option<Colour> {
    if let Some(c) = left_window(x, y).or_else(|| right_window(x, y)) {
        return Some(c);
    }
    if rr(x, y, 340.0, 192.0, 810.0, 482.0, 10.0) {
        return Some(PAPER);
    }
    if rr(x, y, 290.0, 178.0, 860.0, 492.0, 0.0)
        || about(in_left, x, y, 10.0)
        || about(in_right, x, y, 10.0)
    {
        return Some(INK);
    }
    // The lid of the door goes along the far edge and around the corner.
    let moulded = rr(x, y, 20.0, 60.0, 1120.0, 640.0, 5.0)
        || (y >= 145.0 && x >= 1090.0)
        || (y >= 155.0 && x < 40.0);
    Some(if moulded { DOTS } else { INK })
}

/// Where the scene of the mockup (1200 × 896) is on the panel.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) k: f32,
    pub(crate) ox: f32,
    pub(crate) oy: f32,
}

impl Place {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + x * self.k, self.oy + y * self.k)
    }
    fn quad(&self, q: [(f32, f32); 4]) -> [(f32, f32); 4] {
        q.map(|(x, y)| self.p(x, y))
    }
}

/// The VHS cassette, in perspective: the top with the two windows and the
/// label, the long side with its label, and the end with the door. The
/// corners are traced from the mockup.
fn tape(d: &mut Draw, pl: Place, big: &str, small: Option<&str>, name: &str) {
    // The silhouette.
    let hull = [
        (407.0, 610.0),
        (897.0, 317.0),
        (1157.0, 474.0),
        (1157.0, 563.0),
        (1146.0, 577.0),
        (712.0, 834.6),
        (700.0, 841.0),
        (690.0, 845.5),
        (680.0, 847.5),
        (670.0, 847.0),
        (658.0, 844.0),
        (646.0, 839.8),
        (407.0, 700.0),
    ]
    .map(|(x, y)| pl.p(x, y));
    shapes::polygon(&mut d.canvas, &hull, |_, _| INK);

    let g = pl.k * 0.5;
    let u = |v: f32| (v * g).round() as i32;

    // The top.
    let top = Face::new(
        pl.quad([
            (407.0, 610.0),
            (897.0, 317.0),
            (1157.0, 474.0),
            (670.0, 766.0),
        ]),
        1140.0 * g,
        600.0 * g,
    );
    let mut f = flat(d, u(1140.0) as u32, u(600.0) as u32);
    fill_with(&mut f.canvas, g, shell_top);
    // The label: the title, a second line, a rule, the tape length.
    tall_text(
        &mut f,
        big,
        u(365.0),
        u(420.0),
        306.0 * g,
        64.0 * g,
        Align::Centre,
        INK,
    );
    if let Some(small) = small {
        let (ss, st) = fit_line(with_cap(Font::Text, 27.0 * g), small, 420.0 * g, 14.0);
        f.line(ss, &st, u(365.0), u(420.0), 362.0 * g, Align::Centre, INK);
    }
    f.canvas.fill(
        Rect::new(u(362.0), u(405.0), u(426.0) as u32, u(5.0).max(2) as u32),
        INK,
    );
    let ls = with_cap(Font::Bold, 26.0 * g);
    f.line(ls, "T-120", u(368.0), u(414.0), 456.0 * g, Align::Left, INK);
    f.line(ls, "SP", u(368.0), u(414.0), 456.0 * g, Align::Right, INK);
    lay(d, &top, &f.canvas);
    // The white line around the moulded top.
    let (tw, th) = (1140.0 * g, 600.0 * g);
    let at = |x: f32, y: f32| (x * g, y * g);
    let mut line: Vec<(f32, f32)> = vec![
        at(1139.0, 596.0),
        at(22.0, 596.0),
        at(8.0, 590.0),
        at(4.0, 576.0),
        at(4.0, 160.0),
        at(20.0, 152.0),
        at(20.0, 60.0),
        at(1120.0, 60.0),
        at(1120.0, 140.0),
    ];
    for q in &mut line {
        q.0 = q.0.min(tw - 1.0);
        q.1 = q.1.min(th - 1.0);
    }
    trace(d, &top, &line, 4.2, PAPER);
    // The far edge, past the lid: a black line on the edge of the top.
    trace(
        d,
        &top,
        &[(tw - 1.0, 140.0 * g), (tw - 1.0, th - 1.0)],
        5.0,
        INK,
    );

    // The long side: the label with the name, and the moulded lines.
    let side = Face::new(
        pl.quad([
            (670.0, 766.0),
            (1157.0, 474.0),
            (1157.0, 558.0),
            (670.0, 850.0),
        ]),
        1140.0 * g,
        170.0 * g,
    );
    let mut f = flat(d, u(1140.0) as u32, u(170.0) as u32);
    fill_with(&mut f.canvas, g, |x, y| {
        Some(if rr(x, y, 978.0, 62.0, 1018.0, 150.0, 2.0) {
            GREY
        } else if rr(x, y, 240.0, 48.0, 1085.0, 160.0, 12.0) {
            PAPER
        } else {
            CLEAR
        })
    });
    tall_text(
        &mut f,
        name,
        u(262.0),
        u(696.0),
        142.0 * g,
        76.0 * g,
        Align::Centre,
        INK,
    );
    lay(d, &side, &f.canvas);
    let s = |pts: &[(f32, f32)]| pts.iter().map(|q| at(q.0, q.1)).collect::<Vec<_>>();
    trace(
        d,
        &side,
        &s(&[(0.0, 85.0), (22.0, 97.0), (50.0, 105.0), (240.0, 105.0)]),
        4.2,
        PAPER,
    );
    trace(
        d,
        &side,
        &s(&[(1085.0, 103.0), (1139.0, 103.0)]),
        4.2,
        PAPER,
    );
    trace(
        d,
        &side,
        &s(&[
            (147.0, 105.0),
            (147.0, 168.0),
            (218.0, 168.0),
            (218.0, 105.0),
        ]),
        4.2,
        PAPER,
    );

    // The end with the door: the step of the hinge, and the line of the door.
    let end = Face::new(
        pl.quad([
            (407.0, 610.0),
            (670.0, 766.0),
            (670.0, 850.0),
            (407.0, 694.0),
        ]),
        600.0 * g,
        170.0 * g,
    );
    trace(
        d,
        &end,
        &s(&[
            (0.0, 1.0),
            (150.0, 1.0),
            (160.0, 6.0),
            (163.0, 20.0),
            (160.0, 36.0),
            (150.0, 56.0),
            (130.0, 85.0),
            (45.0, 160.0),
        ]),
        4.2,
        PAPER,
    );
    trace(
        d,
        &end,
        &s(&[(130.0, 85.0), (580.0, 85.0), (599.0, 85.0)]),
        4.2,
        PAPER,
    );
}

/// The slipcase, in perspective: the front with the poster, the spine with
/// the title and the price sticker, and the black top. The corners are
/// traced from the mockup.
fn case(d: &mut Draw, v: &Video, pl: Place) {
    let g = pl.k * 0.5625;
    let u = |x: f32| (x * g).round() as i32;
    let lid = pl.quad([(107.0, 168.0), (433.0, 43.0), (503.0, 88.0), (180.0, 210.0)]);
    let spine_q = pl.quad([
        (107.0, 168.0),
        (180.0, 210.0),
        (179.0, 803.0),
        (105.0, 762.0),
    ]);
    let front_q = pl.quad([
        (180.0, 210.0),
        (503.0, 88.0),
        (503.0, 601.0),
        (179.0, 803.0),
    ]);
    shapes::polygon(&mut d.canvas, &lid, |_, _| INK);

    // The front: the poster on a white card.
    let (fw, fh) = (u(646.0), u(1040.0));
    let front = Face::new(front_q, fw as f32, fh as f32);
    let mut f = flat(d, fw as u32, fh as u32);
    let poster = Rect::new(u(28.0), u(28.0), u(580.0) as u32, u(980.0) as u32);
    if v.art.is_none() {
        // The title, above the sticker and the tape.
        let card = Rect::new(
            poster.x,
            poster.y + (poster.h as f32 * 0.16) as i32,
            poster.w,
            (poster.h as f32 * 0.44) as u32,
        );
        f.art_or_title(None, card, PAPER, &headline(v));
        f.canvas.outline(poster, 3, INK);
    }
    front.paint(d, &f.canvas);
    if let Some(art) = v.art.as_ref() {
        let mut img = fit_image(art, poster.w, poster.h, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        front.part(poster).paint_photo(d, &img);
    }
    // On the poster: the VHS mark, HI-FI STEREO, and the sticker.
    let mut o = flat(d, fw as u32, fh as u32);
    o.canvas.fill(Rect::new(0, 0, fw as u32, fh as u32), CLEAR);
    let s = (poster.w as f32 / 560.0).clamp(0.6, 1.2);
    let mark = Style::new(Font::Display, 44.0 * s);
    let mw = shape(mark, "VHS").width;
    let chip = Rect::new(
        poster.x + (24.0 * s) as i32,
        poster.y + (24.0 * s) as i32,
        (mw + 40.0 * s) as u32,
        (mark.cap_height() + 36.0 * s) as u32,
    );
    o.canvas.fill(chip, INK);
    let inner = chip.grow(-(8.0 * s) as i32);
    o.canvas.outline(inner, 3, PAPER);
    o.line(
        mark,
        "VHS",
        inner.x,
        inner.w as i32,
        inner.y as f32 + (inner.h as f32 + mark.cap_height()) / 2.0,
        Align::Centre,
        PAPER,
    );
    let hi = Style::new(Font::Display, 40.0 * s);
    let st = Style::new(Font::Bold, 26.0 * s).tracked(0.12);
    let hw = shape(hi, "HI-FI").width.max(shape(st, "STEREO").width);
    let hchip = Rect::new(
        poster.right() - (24.0 * s) as i32 - (hw + 28.0 * s) as i32,
        chip.y,
        (hw + 28.0 * s) as u32,
        (hi.cap_height() + st.cap_height() + 46.0 * s) as u32,
    );
    o.canvas.fill(hchip, INK);
    let hb = hchip.y as f32 + 12.0 * s + hi.cap_height();
    o.line(
        hi,
        "HI-FI",
        hchip.x,
        hchip.w as i32,
        hb,
        Align::Centre,
        PAPER,
    );
    o.line(
        st,
        "STEREO",
        hchip.x,
        hchip.w as i32,
        hb + 12.0 * s + st.cap_height(),
        Align::Centre,
        PAPER,
    );
    lay_over(d, &front, &o.canvas);
    // BE KIND REWIND: a round white sticker with a red ring, the words on
    // the ring and two rewind arrows.
    let (cx, cy, rx, ry) = (143.0 * g, 881.0 * g, 88.0 * g, 100.0 * g);
    let side = (2.0 * ry).round();
    let disc = Face::new(
        [
            front.at(cx - rx, cy - ry),
            front.at(cx + rx, cy - ry),
            front.at(cx + rx, cy + ry),
            front.at(cx - rx, cy + ry),
        ],
        side,
        side,
    );
    let mut k = flat(d, side as u32, side as u32);
    k.canvas
        .fill(Rect::new(0, 0, side as u32, side as u32), CLEAR);
    let (m, r) = (side / 2.0, side / 2.0 - 1.0);
    k.canvas.disc(m, m, r, PAPER);
    k.canvas.ring(m, m, r * 0.88, r * 0.88 + 3.4, Colour::Red);
    let ws = with_cap(Font::Bold, r * 0.25).tracked(0.03);
    let tilt = -0.3f32;
    shape(ws, "BE KIND").draw_arc(
        &mut k.canvas,
        m,
        m,
        r * 0.53,
        -std::f32::consts::FRAC_PI_2 + tilt,
        true,
        INK,
    );
    shape(ws, "REWIND").draw_arc(
        &mut k.canvas,
        m,
        m,
        r * 0.53 + ws.cap_height(),
        std::f32::consts::FRAC_PI_2 + tilt,
        false,
        INK,
    );
    // Two rewind arrows, turned with the words.
    let (sn, cs) = tilt.sin_cos();
    let turn = |x: f32, y: f32| (m + x * cs - y * sn, m + x * sn + y * cs);
    for i in 0..2 {
        let x0 = -r * 0.44 + i as f32 * r * 0.34;
        shapes::triangle(
            &mut k.canvas,
            [
                turn(x0, 0.0),
                turn(x0 + r * 0.42, -r * 0.27),
                turn(x0 + r * 0.42, r * 0.27),
            ],
            Colour::Red,
        );
    }
    lay_over(d, &disc, &k.canvas);

    // The spine: the price sticker, the title, the thumb notch.
    let (sw, sh) = (u(150.0), u(1190.0));
    let spine = Face::new(spine_q, sw as f32, sh as f32);
    let mut f = flat(d, sw as u32, sh as u32);
    let tag = Rect::new(u(14.0), u(37.0), u(119.0) as u32, u(165.0) as u32);
    shapes::round_rect(&mut f.canvas, tag, 10.0 * g, INK);
    shapes::round_rect(&mut f.canvas, tag.grow(-3), 8.0 * g, Colour::Yellow);
    let small = with_cap(Font::Bold, 23.0 * g);
    let large = with_cap(Font::Bold, 30.0 * g);
    for (st, word, base) in [
        (small, "RENTAL", 92.0),
        (small, "PRICE", 126.0),
        (large, "£1.99", 172.0),
    ] {
        let (st, _) = fit_line(st, word, 97.0 * g, 10.0);
        f.line(st, word, tag.x, tag.w as i32, base * g, Align::Centre, INK);
    }
    // The title reads down the spine.
    let (len, thick) = (u(790.0), u(110.0));
    let mut strip = flat(d, len as u32, thick as u32);
    let cap = 90.0 * g;
    tall_text(
        &mut strip,
        &caps(&headline(v)),
        0,
        len,
        (thick as f32 + cap) / 2.0,
        cap,
        Align::Left,
        INK,
    );
    let (x0, y0) = ((sw - thick) / 2, u(320.0));
    for a in 0..len {
        for b in 0..thick {
            if strip.canvas.get(a, b) == Some(INK.code()) {
                f.canvas.set(x0 + thick - 1 - b, y0 + a, INK);
            }
        }
    }
    let (nx, ny) = (sw as f32 / 2.0, sh as f32);
    f.canvas.disc(nx, ny, 50.0 * g, INK);
    spine.paint(d, &f.canvas);

    // The edges of the card.
    for q in [front_q, spine_q] {
        for i in 0..4 {
            shapes::line(&mut d.canvas, q[i], q[(i + 1) % 4], 4.0, INK);
        }
    }
}

/// A video-rental tape: the slipcase stands at the left, turned so that the
/// front and the spine show. The poster is its front. The tape lies in front
/// of it. The title is large at the top.
fn rental(d: &mut Draw, v: &Video) {
    let ground = ink_of(v, Colour::Blue);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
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
    let meta: Vec<String> = {
        let rated = clean(&v.rating).map(|r| format!("RATED {}", caps(&r)));
        [season_episode(v), clean(&v.year), rated, runtime(v)]
            .into_iter()
            .flatten()
            .collect()
    };
    let portrait = d.portrait;
    let pl = if portrait {
        Place {
            k: 1.08,
            ox: -81.0,
            oy: 610.0,
        }
    } else {
        Place {
            k: 4.0 / 3.0,
            ox: 0.0,
            oy: 0.0,
        }
    };

    // The service, on a tag at the top left.
    let ts = Style::new(Font::Bold, 34.0).tracked(0.08);
    let (ts, tt) = fit_line(ts, &caps(&v.service), 420.0, 28.0);
    let tw = shape(ts, &tt).width - ts.px * ts.tracking;
    let chip = Rect::new(40, 47, tw as u32 + 52, 70);
    shapes::round_rect(&mut d.canvas, chip, 10.0, PAPER);
    let tag_ink = if ground == Colour::Yellow {
        INK
    } else {
        ground
    };
    shape(ts, &tt).draw(
        &mut d.canvas,
        chip.x as f32 + 26.0,
        chip.y as f32 + (70.0 + ts.cap_height()) / 2.0,
        tag_ink,
    );

    // The title and the line of facts.
    let stretch = TALL;
    let (hx, hw, top, hmax, lines) = if portrait {
        (60, 1080, 150, 330.0, 3)
    } else {
        (731, 813, 64, 215.0, 2)
    };
    let hf = fit_box(
        display(200.0),
        &caps(&headline(v)),
        hw as f32,
        hmax / stretch,
        lines,
        0.9,
        56.0,
    );
    let cap = (hf.style.cap_height().ceil() * stretch) as i32;
    let gap = (hf.style.cap_height() * 0.3) as i32;
    let n = hf.lines.len() as i32;
    let facts = (!meta.is_empty()).then(|| {
        let cap = if portrait { 58.0 } else { 52.0 };
        let (ms, mt) = fit_line(
            with_cap(Font::Display, cap),
            &meta.join(" · "),
            hw as f32,
            24.0,
        );
        Fitted {
            style: ms,
            lines: vec![mt],
        }
    });
    let facts_h = facts
        .as_ref()
        .map_or(0, |f| 56 + (f.style.cap_height() * 1.3) as i32);
    // In portrait, the block is in the middle of the space above the case.
    let top = if portrait {
        let block = n * cap + (n - 1) * gap + facts_h;
        top.max(150 + (490 - block) / 2)
    } else {
        top
    };
    let hb = d.tall_block(&hf, hx, hw, top, stretch, gap, Align::Left, fg);
    if let Some(mf) = facts {
        d.tall_block(&mf, hx, hw, hb + 56, 1.3, 0, Align::Left, fg);
    }

    case(d, v, pl);
    tape(d, pl, &big, small.as_deref(), &caps(&headline(v)));

    // The state, on a sticker at the bottom right.
    let words: Vec<&str> = state(v, "NOW WATCHING").split(' ').collect();
    let ss = Style::new(Font::Bold, 30.0).tracked(0.22);
    let widest = words
        .iter()
        .map(|w| shape(ss, w).width - ss.px * ss.tracking)
        .fold(0.0f32, f32::max);
    let step = ss.cap_height() + 16.0;
    let (sw, sh) = (
        widest as u32 + 56,
        (step * words.len() as f32 + 34.0) as u32,
    );
    let mut f = flat(d, sw, sh);
    f.canvas.fill(Rect::new(0, 0, sw, sh), CLEAR);
    let (fill, ink) = if ground == Colour::Red {
        (INK, PAPER)
    } else {
        (Colour::Red, INK)
    };
    shapes::round_rect(&mut f.canvas, Rect::new(0, 0, sw, sh), 12.0, fill);
    for (i, w) in words.iter().enumerate() {
        let base = 17.0 + ss.cap_height() + 8.0 + step * i as f32;
        let ww = shape(ss, w).width - ss.px * ss.tracking;
        shape(ss, w).draw(&mut f.canvas, (sw as f32 - ww) / 2.0, base, ink);
    }
    let c = pl.p(1076.0, 829.0);
    let c = (
        c.0.min(d.w() as f32 - sw as f32 / 2.0 - 30.0),
        c.1.min(d.h() as f32 - sh as f32 / 2.0 - 30.0),
    );
    let sticker = Face::new(turned(c, sw as f32, sh as f32, 5.0), sw as f32, sh as f32);
    lay_over(d, &sticker, &f.canvas);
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
            for layout in [Layout::Tube, Layout::OneSheet, Layout::Rental] {
                for o in [Orientation::Landscape, Orientation::Portrait] {
                    render(&v, layout, &p, o, ArtTone::default());
                }
            }
        }
    }
}

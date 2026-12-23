//! Lobby one-sheet and Rental tape for the small panels.
//!
//! Each layout keeps the one idea of its 13.3" layout, in a new
//! arrangement for the size:
//!
//! - Lobby one-sheet: the poster in a frame of lamps, with a plate below
//!   it. The plate has the state. The lamps have no light when the item
//!   is paused.
//! - Rental tape: the poster as the sleeve of a rental tape, with the
//!   service on a shop sticker. A video tape is below the title, and its
//!   label has the state.
//!
//! The drawings are flat. The sizes come from [`Sizes`].

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::small::Sizes;
use crate::small_kit::{Column, Face, Words, best_plan, service_line};
use crate::small_music::{tag, tag_width};
use crate::text::{self, Font, Style, caps};
use crate::video::{Kind, Video, clean, episode_title, headline, runtime, state};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// One ink from the poster. Never white or black: the scenes need a
/// field of colour.
fn ink_of(v: &Video, fallback: Colour) -> Colour {
    match v.art.as_ref().and_then(crate::ink::main_ink) {
        Some(c) if c != PAPER && c != INK => c,
        _ => fallback,
    }
}

/// The small row: the series and the episode, or the facts of a film.
fn facts(v: &Video) -> Option<String> {
    let parts: Vec<String> = match v.kind {
        Kind::Episode => [
            clean(&v.season).map(|s| format!("SERIES {s}")),
            clean(&v.episode).map(|e| format!("EPISODE {e}")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        Kind::Film => [
            clean(&v.year),
            runtime(v),
            clean(&v.rating).map(|r| caps(&r)),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The place of the poster in a box of `max_w` × `max_h`, with the shape
/// of the art. With no art, the shape is that of a poster.
fn poster_size(v: &Video, max_w: i32, max_h: i32) -> (i32, i32) {
    let shape = v
        .art
        .as_ref()
        .map_or(0.68, |a| a.width() as f32 / a.height() as f32)
        .clamp(0.6, 1.78);
    let (mw, mh) = (max_w.max(1) as f32, max_h.max(1) as f32);
    if mw / mh > shape {
        ((mh * shape) as i32, mh as i32)
    } else {
        (mw as i32, (mw / shape) as i32)
    }
}

fn poster(d: &mut Draw, v: &Video, r: Rect, ground: Colour) {
    let ink = if ground == Colour::Blue {
        Colour::Red
    } else {
        Colour::Blue
    };
    d.art_or_title(v.art.as_ref(), r, ink, &headline(v));
    d.keep(r);
}

fn words(v: &Video) -> (String, Option<String>, Vec<String>) {
    (
        headline(v),
        episode_title(v),
        facts(v).into_iter().collect(),
    )
}

/// True for a picture that is much wider than it is high: a 16:9 still
/// of a TV episode. In landscape, such a picture has its own arrangement.
/// The picture is at the top left, the name is below it across the
/// panel, and the smaller texts are in a column at the right.
fn wide(v: &Video) -> bool {
    v.art
        .as_ref()
        .is_some_and(|a| a.width() as f32 > a.height() as f32 * 1.3)
}

/// The texts of the side column of a wide picture, with their height: the
/// episode title, and each fact on its own line.
struct Side {
    second: Option<text::Fitted>,
    facts: Vec<String>,
    px: f32,
}

impl Side {
    fn fit(z: &Sizes, v: &Video, w: i32, h: f32) -> Self {
        let small = Style::new(Font::Text, z.small);
        let mut facts: Vec<String> = facts(v)
            .map(|f| f.split(" · ").map(str::to_string).collect())
            .unwrap_or_default();
        facts.retain(|f| text::width(small, f) <= w as f32);
        let name = episode_title(v);
        // The episode title gets more lines before it loses letters. A
        // fact goes away, from the last fact, before the title does.
        loop {
            let facts_h = facts.len() as f32 * z.small * 1.5;
            let second = name.as_deref().map(|n| {
                let room = (h - facts_h).max(z.artist);
                let lines = ((room / (z.artist * 1.15)).floor() as usize).clamp(1, 6);
                let style = Style::new(Font::Bold, z.artist);
                text::fit(style, n, w as f32, lines, z.small)
            });
            let cut = second
                .as_ref()
                .is_some_and(|f| f.lines.iter().any(|l| l.ends_with('…')));
            if !cut || facts.is_empty() {
                return Self {
                    second,
                    facts,
                    px: z.small,
                };
            }
            facts.pop();
        }
    }

    fn height(&self) -> f32 {
        let second = self
            .second
            .as_ref()
            .map_or(0.0, |f| text::block_height(f, 1.15) + self.px * 0.7);
        second + self.facts.len() as f32 * self.px * 1.5
    }

    /// Draws the column with its last line at `foot`.
    fn draw(&self, d: &mut Draw, x: i32, w: i32, foot: f32, c: Colour) {
        let mut y = foot - self.height();
        if let Some(f) = &self.second {
            y = d.lines(f, x, w, y, 1.15, Align::Left, c) + self.px * 0.7;
        }
        let small = Style::new(Font::Text, self.px);
        for f in &self.facts {
            y += self.px * 1.5;
            d.line(small, f, x, w, y - self.px * 0.5, Align::Left, c);
        }
    }
}

/// The text of a wide picture, across the panel below the picture. The
/// title gets the number of lines that gives it the largest size.
fn wide_text(d: &mut Draw, z: &Sizes, words: &Words, top: i32, c: Colour) {
    let (w, m) = (d.w(), z.margin);
    let bottom = d.h() - m;
    let tw = w - 2 * m;
    let room = (bottom - top) as f32;
    let mut best: Option<Column> = None;
    for lines in 1..=3 {
        let col = Column::fit(z, Face::Caps, words, tw as f32, room, room, lines);
        let better = match &best {
            None => true,
            Some(b) => {
                (b.cut() && !col.cut())
                    || (b.cut() == col.cut()
                        && col.rows.len() >= b.rows.len()
                        && col.title.style.px > b.title.style.px * 1.15)
            }
        };
        if better {
            best = Some(col);
        }
    }
    let col = best.expect("one plan or more");
    let y = top as f32 + (room - col.height()).max(0.0) / 2.0;
    col.draw(d, m, tw, y, Align::Left, (c, c, c));
}

// ------------------------------------------------------------ Lobby one-sheet

/// The frame of lamps around `poster`, and the plate below it with the
/// state. Returns the box of the frame and the plate.
fn lightbox(d: &mut Draw, v: &Video, z: &Sizes, poster_r: Rect) -> Rect {
    let f = frame_width(z);
    let frame = poster_r.grow(f);
    d.canvas.fill(frame, INK);
    // The lamps: yellow with light, white rings with no light.
    let rad = f as f32 * 0.24;
    let lamp = |d: &mut Draw, cx: f32, cy: f32| {
        if v.paused {
            d.canvas.ring(cx, cy, rad - 2.0, rad, PAPER);
        } else {
            d.canvas.disc(cx, cy, rad, Colour::Yellow);
        }
    };
    let pitch = f as f32 * 1.05;
    let along = |from: f32, to: f32| {
        let n = ((to - from) / pitch).round().max(1.0) as i32;
        (0..=n).map(move |i| from + (to - from) * i as f32 / n as f32)
    };
    let (x0, x1) = (
        frame.x as f32 + f as f32 / 2.0,
        frame.right() as f32 - f as f32 / 2.0,
    );
    let (y0, y1) = (
        frame.y as f32 + f as f32 / 2.0,
        frame.bottom() as f32 - f as f32 / 2.0,
    );
    for x in along(x0, x1) {
        lamp(d, x, y0);
        lamp(d, x, y1);
    }
    for y in along(y0, y1).skip(1) {
        if y < y1 - 1.0 {
            lamp(d, x0, y);
            lamp(d, x1, y);
        }
    }
    // The plate.
    let word = state(v, "NOW SHOWING");
    let style = Style::new(Font::Bold, z.small).tracked(0.14);
    let plate_h = plate_height(z);
    let pw = (text::width(style, word) + z.small * 1.6).ceil() as i32;
    let pw = pw.max(frame.w as i32 * 2 / 3).min(frame.w as i32);
    let plate = Rect::new(
        frame.x + (frame.w as i32 - pw) / 2,
        frame.bottom(),
        pw as u32,
        plate_h as u32,
    );
    d.canvas.fill(plate, INK);
    let base = plate.y as f32 + (plate_h as f32 + style.cap_height()) / 2.0 - 1.0;
    let (s, t) = text::fit_line(style, word, pw as f32 - z.small, z.small);
    d.line(s, &t, plate.x, pw, base, Align::Centre, PAPER);
    Rect::new(frame.x, frame.y, frame.w, frame.h + plate_h as u32)
}

fn frame_width(z: &Sizes) -> i32 {
    (z.small * 1.05).round() as i32
}

fn plate_height(z: &Sizes) -> i32 {
    (z.small * 2.0).round() as i32
}

/// The lobby of a cinema: the poster in a frame of lamps, and the name of
/// the film or the show beside it.
pub(crate) fn one_sheet(d: &mut Draw, v: &Video) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(v, Colour::Red);
    let fg = text_on(ground);
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let f = frame_width(&z);
    let extra = 2 * f + plate_height(&z);
    let (title, second, rows) = words(v);
    let words = Words {
        title: &title,
        second: second.as_deref(),
        rows,
    };
    let gap = (z.small * 1.1).round() as i32;

    if d.portrait {
        let service_h = Style::new(Font::Bold, z.small).cap_height().ceil() as i32;
        let col = Column::fit(
            &z,
            Face::Caps,
            &words,
            tw as f32,
            area as f32 * 0.3,
            z.title * 2.4,
            3,
        );
        let text_h = col.height().ceil() as i32 + gap + service_h;
        let room = area - text_h - gap;
        let (pw, ph) = poster_size(v, tw - 2 * f, room - extra);
        let y = top + (room - ph - extra) / 2 + f;
        let r = Rect::new((w - pw) / 2, y, pw as u32, ph as u32);
        lightbox(d, v, &z, r);
        poster(d, v, r, ground);
        col.draw(
            d,
            m,
            tw,
            (bottom - text_h) as f32,
            Align::Centre,
            (fg, fg, fg),
        );
        service_line(d, &v.service, &z, m, tw, bottom as f32, Align::Centre, fg);
        return;
    }

    if wide(v) {
        let side_w = (tw as f32 * 0.3) as i32;
        let most_h = (area as f32 * 0.68) as i32 - extra;
        let (pw, ph) = poster_size(v, tw - side_w - m - 2 * f, most_h);
        let r = Rect::new(m + f, top + f, pw as u32, ph as u32);
        let boxed = lightbox(d, v, &z, r);
        poster(d, v, r, ground);
        let x = boxed.right() + m;
        let cw = w - m - x;
        let label = tag(d, &caps(&v.service), z.small, x, cw, top, true, INK);
        let room = (boxed.bottom() - label.bottom() - gap) as f32;
        Side::fit(&z, v, cw, room).draw(d, x, cw, boxed.bottom() as f32, fg);
        let head = Words {
            title: &title,
            second: None,
            rows: Vec::new(),
        };
        wide_text(d, &z, &head, boxed.bottom() + gap, fg);
        return;
    }

    let (pw, ph) = poster_size(v, (w as f32 * 0.46) as i32 - 2 * f, area - extra);
    let y = top + (area - ph - extra) / 2 + f;
    let r = Rect::new(m + f, y, pw as u32, ph as u32);
    let boxed = lightbox(d, v, &z, r);
    poster(d, v, r, ground);
    let x = boxed.right() + m;
    let cw = w - m - x;
    // The service is a label at the top of the column.
    let service = caps(&v.service);
    let label = tag(d, &service, z.small, x, cw, top, true, INK);
    let after = label.bottom() + gap;
    let room = (bottom - after) as f32;
    let col = Column::fit(&z, Face::Caps, &words, cw as f32, room, z.title * 3.0, 4);
    let y = after as f32 + (room - col.height()).max(0.0) / 2.0;
    col.draw(d, x, cw, y, Align::Left, (fg, fg, fg));
}

// --------------------------------------------------------------- Rental tape

/// The height of a video tape of this width.
fn tape_height(w: i32) -> i32 {
    (w as f32 * 0.56).round() as i32
}

/// A flat video tape in `r`: a black shell with a white edge, a window
/// with the two reels, and a white label with `word`.
fn video_tape(d: &mut Draw, z: &Sizes, r: Rect, word: &str, word_ink: Colour) {
    let (w, h) = (r.w as f32, r.h as f32);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let (ax, ay) = (r.x + (w * x0).round() as i32, r.y + (h * y0).round() as i32);
        let (bx, by) = (r.x + (w * x1).round() as i32, r.y + (h * y1).round() as i32);
        Rect::new(ax, ay, (bx - ax).max(1) as u32, (by - ay).max(1) as u32)
    };
    let t = (w / 110.0).round().max(2.0) as i32;
    shapes::round_rect(&mut d.canvas, r, w * 0.03, INK);
    shapes::round_ring(&mut d.canvas, r, w * 0.03, t, PAPER);
    // The window and the two reels.
    let window = rect(0.09, 0.12, 0.91, 0.58);
    shapes::round_ring(&mut d.canvas, window, h * 0.05, t, PAPER);
    let cy = r.y as f32 + h * 0.35;
    for fx in [0.29, 0.71] {
        let cx = r.x as f32 + w * fx;
        d.canvas.disc(cx, cy, h * 0.17, PAPER);
        d.canvas.disc(cx, cy, h * 0.075, INK);
        d.canvas.disc(cx, cy, h * 0.03, PAPER);
    }
    d.canvas.fill(rect(0.455, 0.12, 0.545, 0.58), PAPER);
    d.keep(rect(0.0, 0.0, 1.0, 0.6));
    // The label.
    let label = rect(0.09, 0.66, 0.91, 0.9);
    shapes::round_rect(&mut d.canvas, label, h * 0.03, PAPER);
    let style = Style::new(Font::Bold, z.small).tracked(0.12);
    let (s, text) = text::fit_line(style, word, label.w as f32 - z.small * 0.8, z.small);
    let base = label.y as f32 + (label.h as f32 + s.cap_height()) / 2.0;
    d.line(
        s,
        &text,
        label.x,
        label.w as i32,
        base,
        Align::Centre,
        word_ink,
    );
}

/// The width of a tape for a column of `cw`: the label has room for the
/// longest state word.
fn tape_width(z: &Sizes, cw: i32, most: i32) -> i32 {
    let word = Style::new(Font::Bold, z.small).tracked(0.12);
    let least = ((text::width(word, "NOW WATCHING") + z.small * 0.8) / 0.82).ceil() as i32;
    most.max(least).min(cw)
}

/// The sticker of the shop on the sleeve: the service on yellow.
fn shop_sticker(d: &mut Draw, v: &Video, z: &Sizes, sleeve: Rect, room: i32) {
    let service = caps(&v.service);
    let w = tag_width(&service, z.small).min(room);
    let x = (sleeve.x - z.margin / 3).max(2);
    let y = sleeve.y + (z.small * 0.9) as i32;
    tag(d, &service, z.small, x, w, y, false, Colour::Yellow);
}

/// A tape from the rental shop: the poster is the sleeve, and the tape is
/// below the title.
pub(crate) fn rental(d: &mut Draw, v: &Video) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(v, Colour::Blue);
    let fg = text_on(ground);
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;
    let edge = (z.small * 0.3).round().max(3.0) as i32;
    let (title, second, rows) = words(v);
    let words = Words {
        title: &title,
        second: second.as_deref(),
        rows,
    };
    let word = state(v, "NOW WATCHING");
    let word_ink = if v.paused { Colour::Red } else { INK };

    if d.portrait {
        let col = Column::fit(
            &z,
            Face::Caps,
            &words,
            tw as f32,
            area as f32 * 0.28,
            z.title * 2.4,
            3,
        );
        let mut tape_w = 0;
        let mut size = (0, 0);
        for share in [0.5, 0.42] {
            tape_w = tape_width(&z, tw, (tw as f32 * share) as i32);
            let used = tape_height(tape_w) + 2 * gap + col.height().ceil() as i32;
            size = poster_size(v, tw - 2 * edge, area - used - 2 * edge);
            if size.1 as f32 >= area as f32 * 0.4 {
                break;
            }
        }
        let tape = Rect::new(
            (w - tape_w) / 2,
            bottom - tape_height(tape_w),
            tape_w as u32,
            tape_height(tape_w) as u32,
        );
        video_tape(d, &z, tape, word, word_ink);
        let col_top = tape.y as f32 - gap as f32 - col.height();
        col.draw(d, m, tw, col_top, Align::Centre, (fg, fg, fg));
        let room = col_top as i32 - gap - top;
        let r = Rect::new(
            (w - size.0) / 2,
            top + (room - size.1).max(0) / 2,
            size.0 as u32,
            size.1 as u32,
        );
        d.canvas.fill(r.grow(edge), PAPER);
        poster(d, v, r, ground);
        shop_sticker(d, v, &z, r, tw);
        return;
    }

    if wide(v) {
        // The tape is at the right of the sleeve, in the middle of the
        // height of the sleeve. All the text is below them.
        let side_w = tape_width(&z, tw / 2, (tw as f32 * 0.3) as i32);
        let most_h = (area as f32 * 0.5) as i32 - 2 * edge;
        let (pw, ph) = poster_size(v, tw - side_w - m - 2 * edge, most_h);
        let r = Rect::new(m + edge, top + edge, pw as u32, ph as u32);
        d.canvas.fill(r.grow(edge), PAPER);
        poster(d, v, r, ground);
        shop_sticker(d, v, &z, r, r.w as i32 + m / 3);
        let sleeve = r.grow(edge);
        let x = sleeve.right() + m;
        let cw = w - m - x;
        let tape_w = tape_width(&z, cw, cw);
        let tape_h = tape_height(tape_w);
        let tape = Rect::new(
            w - m - tape_w,
            sleeve.y + (sleeve.h as i32 - tape_h) / 2,
            tape_w as u32,
            tape_h as u32,
        );
        video_tape(d, &z, tape, word, word_ink);
        let below = sleeve.bottom().max(tape.bottom()) + gap;
        wide_text(d, &z, &words, below, fg);
        return;
    }

    let (pw, ph) = poster_size(v, (w as f32 * 0.44) as i32 - 2 * edge, area - 2 * edge);
    let r = Rect::new(m + edge, top + (area - ph) / 2, pw as u32, ph as u32);
    d.canvas.fill(r.grow(edge), PAPER);
    poster(d, v, r, ground);
    let x = r.right() + edge + m;
    let cw = w - m - x;
    // The title is the hero: the tape becomes smaller before the title
    // loses letters.
    // The tape is not narrower than its word, so on a panel with large
    // text the title then becomes smaller before a row goes away.
    let plans = [
        (0.42, 2.8),
        (0.34, 2.8),
        (0.27, 2.8),
        (0.2, 2.8),
        (0.2, 2.1),
        (0.2, 1.6),
    ]
    .map(|(share, most)| {
        let tape_w = tape_width(&z, cw, (area as f32 * share / 0.56) as i32);
        let tape = Rect::new(
            x,
            bottom - tape_height(tape_w),
            tape_w as u32,
            tape_height(tape_w) as u32,
        );
        let room = (tape.y - gap - top) as f32;
        let col = Column::fit(&z, Face::Caps, &words, cw as f32, room, z.title * most, 4);
        ((tape, room), col)
    });
    let ((tape, room), col) = best_plan(plans.into());
    video_tape(d, &z, tape, word, word_ink);
    let y = top as f32 + (room - col.height()).max(0.0) / 2.0;
    col.draw(d, x, cw, y, Align::Left, (fg, fg, fg));
    shop_sticker(d, v, &z, r, r.w as i32 + m / 3);
}

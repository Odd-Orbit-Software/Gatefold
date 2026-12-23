//! Off the shelf, Library book, Paperback and Open book for the small
//! panels: the audiobook layouts that are not a listing.
//!
//! Each layout keeps the one idea of its 13.3" layout, in a new
//! arrangement for the size:
//!
//! - Off the shelf: the book stands with its cover to the front, on a
//!   shelf, beside the spines of other books. The title is across the
//!   top.
//! - Library book: a library card with the title and the credits, and a
//!   red stamp with the date that the book is due.
//! - Paperback: the cover on a black book with the author, a red disc
//!   with the number of the book, and the credits under rules.
//! - Open book: an open book with the cover on the left page, the title
//!   on the right page, and a red ribbon.
//!
//! The drawings are flat. The sizes come from [`Sizes`].

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::small::Sizes;
use crate::small_kit::{Column, Face, Labels, Words, first_fit, label_fills, row_style};
use crate::small_music::cut;
use crate::spoken::{Spoken, clean, number};
use crate::text::{self, Font, Style, block_height, caps, fit, fit_box, fit_line};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// One ink from the cover. Never white or black: the scenes need a field
/// of colour. `not` is an ink that the scene uses for a drawing.
fn ink_of(s: &Spoken, fallback: Colour, not: Colour) -> Colour {
    match s.art.as_ref().and_then(crate::ink::main_ink) {
        Some(c) if c != PAPER && c != INK && c != not => c,
        _ => fallback,
    }
}

fn state(s: &Spoken) -> &'static str {
    if s.paused { "PAUSED" } else { "NOW LISTENING" }
}

/// "HARBOUR TALES · BOOK 2", or the part that the service gives.
fn series_line(s: &Spoken) -> Option<String> {
    match (clean(&s.series), number(&s.part)) {
        (Some(n), Some(p)) => Some(format!("{} · BOOK {p}", caps(&n))),
        (Some(n), None) => Some(caps(&n)),
        (None, Some(p)) => Some(format!("BOOK {p}")),
        _ => None,
    }
}

/// The series for a column of `w`: one line, or the name and then the
/// number of the book on a second line.
fn series_lines(s: &Spoken, style: Style, w: f32) -> Vec<String> {
    let Some(one) = series_line(s) else {
        return Vec::new();
    };
    if text::width(style, &one) <= w {
        return vec![one];
    }
    match (clean(&s.series), number(&s.part)) {
        (Some(n), Some(p)) => vec![text::ellipsize(style, &caps(&n), w), format!("BOOK {p}")],
        _ => vec![text::ellipsize(style, &one, w)],
    }
}

/// The credits as rows. The reader goes away before the author.
fn credit_rows(s: &Spoken) -> Vec<String> {
    [
        clean(&s.narrator).map(|n| format!("Read by {n}")),
        clean(&s.by).map(|a| format!("Written by {a}")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The credits for a column of `w`. An author that is too long for the
/// width has "by" and not "Written by". A reader that is too long for
/// the width does not show: a part of a name has no use.
fn credit_rows_for(s: &Spoken, z: &Sizes, w: i32) -> Vec<String> {
    let style = row_style(z);
    let reader = clean(&s.narrator)
        .map(|n| format!("Read by {n}"))
        .filter(|t| text::width(style, t) <= w as f32);
    let author = clean(&s.by)
        .map(|a| vec![format!("Written by {a}"), format!("by {a}")])
        .and_then(|forms| first_fit(&forms, style, w as f32));
    [reader, author].into_iter().flatten().collect()
}

/// The series as one row for a column of `w`, from the longest form.
fn series_row(s: &Spoken, z: &Sizes, w: i32) -> Option<String> {
    let forms: Vec<String> = match (clean(&s.series), number(&s.part)) {
        (Some(n), Some(p)) => vec![
            format!("{} · BOOK {p}", caps(&n)),
            format!("{} · {p}", caps(&n)),
            format!("BOOK {p}"),
        ],
        (Some(n), None) => vec![caps(&n)],
        (None, Some(p)) => vec![format!("BOOK {p}")],
        _ => Vec::new(),
    };
    first_fit(&forms, row_style(z), w as f32)
}

/// The size of the cover in a box of `max_w` × `max_h`, with the shape of
/// the art. With no art, the cover is a square.
fn cover_size(s: &Spoken, max_w: i32, max_h: i32) -> (i32, i32) {
    let shape = s
        .art
        .as_ref()
        .map_or(1.0, |a| a.width() as f32 / a.height() as f32)
        .clamp(0.6, 1.3);
    let (mw, mh) = (max_w.max(1) as f32, max_h.max(1) as f32);
    if mw / mh > shape {
        ((mh * shape) as i32, mh as i32)
    } else {
        (mw as i32, (mw / shape) as i32)
    }
}

/// The cover in `r`. With no art, the title is on a field of one ink.
fn cover(d: &mut Draw, s: &Spoken, r: Rect, ground: Colour) {
    let ink = if ground == Colour::Red {
        Colour::Blue
    } else {
        Colour::Red
    };
    d.art_or_title(s.art.as_ref(), r, ink, &s.title);
    d.keep(r);
}

fn fill_ground(d: &mut Draw, ground: Colour) {
    let (w, h) = (d.w() as u32, d.h() as u32);
    d.canvas.fill(Rect::new(0, 0, w, h), ground);
}

// ------------------------------------------------------------------ Open book

/// An open book. The cover is on the left page. The right page has the
/// series, the title and the credits. A red ribbon is in the middle.
pub(crate) fn open_book(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(s, Colour::Green, Colour::Red);
    fill_ground(d, ground);
    let (top, bottom) = (m, h - m);
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;
    let labels = Labels::fit(state(s), s.paused, &s.service, z.small, tw);
    let ly = bottom - labels.height();
    labels.draw(d, m, tw, ly, true, label_fills(ground, s.paused));
    // The book: the boards, the pages and the edges of the pages.
    let book = Rect::new(m, top, tw as u32, (ly - gap - top).max(1) as u32);
    shapes::round_rect(&mut d.canvas, book, 6.0, INK);
    let pages = Rect::new(book.x + 4, book.y + 4, book.w - 8, book.h - 8);
    d.canvas.fill(pages, PAPER);
    for i in 1..=2 {
        for x in [pages.x + i * 4, pages.right() - 1 - i * 4] {
            d.canvas.fill(Rect::new(x, pages.y, 1, pages.h), INK);
        }
    }
    let pp = (z.small * 0.9).round() as i32;
    let edge = 10;
    let rw = (z.small * 0.8).round() as i32;
    let tail = (gap as f32 * 0.8) as i32;
    let series_style = Style::new(Font::Bold, z.small).tracked(0.1);
    // The text of a page, in the middle of the room of the page.
    // With `dry`, it draws nothing. It gives the grade of the page: 0 if
    // the page shows the series, the title and all the credits.
    let page_text = |d: &mut Draw, x: i32, pw: i32, y: i32, ph: i32, lines: usize, dry: bool| {
        let words = Words {
            title: &s.title,
            second: None,
            rows: credit_rows_for(s, &z, pw),
        };
        // The series is on one line. If it is too long, the number of
        // the book goes on a second line. The series goes away before
        // the title loses letters.
        // The author is more important than the series: the series gets
        // fewer lines, and then goes away, before a credit goes away.
        let step = z.small * 1.4;
        let full = series_lines(s, series_style, pw as f32);
        let short: Vec<String> = match (full.len(), number(&s.part)) {
            (2, Some(p)) => vec![format!("BOOK {p}")],
            _ => full.clone(),
        };
        let plan = |series: &Vec<String>| {
            let series_h = if series.is_empty() {
                0
            } else {
                (series_style.cap_height() + step * (series.len() as f32 - 1.0)).ceil() as i32 + gap
            };
            let room = (ph - series_h) as f32;
            let col = Column::fit(
                &z,
                Face::Caps,
                &words,
                pw as f32,
                room,
                z.title * 2.4,
                lines,
            );
            (series_h, col)
        };
        // In sequence: the series, then only the number of the book, then
        // no series. A credit goes away only after the series. The grade
        // is 0 for the best page.
        let forms = [full, short, Vec::new()];
        let whole = |f: &Vec<String>, least: usize| {
            let c = plan(f).1;
            !c.cut() && c.rows.len() >= least.min(words.rows.len())
        };
        let found = [usize::MAX, 1, 0]
            .iter()
            .enumerate()
            .find_map(|(step, &least)| {
                let k = forms.iter().position(|f| whole(f, least))?;
                Some((step * 3 + k, k))
            });
        let (grade, k) = found.unwrap_or((9, 2));
        let series = forms[k].clone();
        let (series_h, col) = plan(&series);
        if dry {
            return grade;
        }
        for (i, t) in series.iter().enumerate() {
            let base = y as f32 + series_style.cap_height() + step * i as f32;
            d.line(series_style, t, x, pw, base, Align::Centre, INK);
        }
        let room = (ph - series_h) as f32;
        let cy = (y + series_h) as f32 + (room - col.height()).max(0.0) / 2.0;
        col.draw(d, x, pw, cy, Align::Centre, (INK, INK, INK));
        grade
    };
    let ribbon = |d: &mut Draw, x: i32, from: i32| {
        let end = book.bottom() + tail;
        d.canvas.fill(
            Rect::new(x, from, rw as u32, (end - from) as u32),
            Colour::Red,
        );
        let (l, r, e) = (x as f32, (x + rw) as f32, end as f32);
        shapes::triangle(
            &mut d.canvas,
            [
                (l, e + 1.0),
                (r, e + 1.0),
                ((l + r) / 2.0, e - rw as f32 * 0.6),
            ],
            ground,
        );
    };

    if d.portrait {
        // One page: the cover above the text.
        let (px, pw) = (pages.x + edge + pp, pages.w as i32 - 2 * (edge + pp));
        let inner_h = pages.h as i32 - 2 * pp;
        // The ribbon comes out at the foot only, so the text has the
        // full width of the page.
        let foot = pages.bottom() - pp;
        // The cover becomes smaller before the number of the book or the
        // author goes away.
        let place = |share: f32| {
            let (cw, ch) = cover_size(s, pw, (inner_h as f32 * share) as i32);
            Rect::new(px + (pw - cw) / 2, pages.y + pp, cw as u32, ch as u32)
        };
        let shares = [0.56, 0.48, 0.4];
        let grade = |share: f32, d: &mut Draw| {
            let y = place(share).bottom() + gap;
            page_text(d, px, pw, y, foot - y, 4, true)
        };
        let mut share = shares[0];
        let mut best = grade(share, d);
        for next in &shares[1..] {
            let g = grade(*next, d);
            if g < best {
                (share, best) = (*next, g);
            }
        }
        let r = place(share);
        cover(d, s, r, ground);
        let y = r.bottom() + gap;
        page_text(d, px, pw, y, foot - y, 4, false);
        ribbon(d, pages.right() - edge - pp - 2 * rw, foot + pp / 2);
        return;
    }

    let mid = pages.x + pages.w as i32 / 2;
    d.canvas.fill(Rect::new(mid - 1, pages.y, 2, pages.h), INK);
    let half = mid - pages.x - edge - 2 * pp;
    let inner_h = pages.h as i32 - 2 * pp;
    let (cw, ch) = cover_size(s, half, inner_h);
    let r = Rect::new(
        pages.x + edge + pp + (half - cw) / 2,
        pages.y + pp + (inner_h - ch) / 2,
        cw as u32,
        ch as u32,
    );
    cover(d, s, r, ground);
    ribbon(d, mid + 2, pages.y);
    let x = mid + 2 + rw + pp;
    let pw = pages.right() - edge - pp - x;
    page_text(d, x, pw, pages.y + pp, inner_h, 5, false);
}

// --------------------------------------------------------------- Library book

/// The stamp of the library in `r`: the date that the book is due, in
/// red. A high stamp has DUE BACK above the date.
fn due_stamp(d: &mut Draw, z: &Sizes, r: Rect, date: &str) {
    d.canvas.fill(r, PAPER);
    d.canvas.outline(r, 3, Colour::Red);
    let inner = r.w as f32 - z.small * 1.2;
    let cap = Style::new(Font::Display, 100.0).cap_height() / 100.0;
    let label = Style::new(Font::Bold, z.small).tracked(0.14);
    let two = r.h as f32 >= z.small * 4.4;
    if two {
        let room = r.h as f32 - z.small * 1.4 - label.cap_height() - z.small * 0.7;
        let style = Style::new(Font::Display, (room / cap).min(z.title * 2.2)).tracked(0.02);
        let (st, t) = fit_line(style, date, inner, z.small);
        let used = label.cap_height() + z.small * 0.7 + st.cap_height();
        let top = r.y as f32 + (r.h as f32 - used) / 2.0;
        let base = top + label.cap_height();
        d.line(
            label,
            "DUE BACK",
            r.x,
            r.w as i32,
            base,
            Align::Centre,
            Colour::Red,
        );
        let base = base + z.small * 0.7 + st.cap_height();
        d.line(st, &t, r.x, r.w as i32, base, Align::Centre, Colour::Red);
    } else {
        let text = format!("DUE {date}");
        let px = ((r.h as f32 - z.small * 0.9) / cap).min(z.title * 1.4);
        let style = Style::new(Font::Display, px.max(z.small)).tracked(0.03);
        let (st, t) = fit_line(style, &text, inner, z.small);
        let base = r.y as f32 + (r.h as f32 + st.cap_height()) / 2.0;
        d.line(st, &t, r.x, r.w as i32, base, Align::Centre, Colour::Red);
    }
}

/// The card of the library in `card`: a red band, the title and the
/// rows. Returns the last baseline.
fn library_card(
    d: &mut Draw,
    z: &Sizes,
    words: &Words,
    card: Rect,
    lines: usize,
    room: i32,
) -> f32 {
    d.canvas.fill(card, PAPER);
    d.canvas.outline(card, 2, INK);
    let band = (z.small * 0.5).round() as u32;
    d.canvas.fill(
        Rect::new(card.x + 2, card.y + 2, card.w - 4, band),
        Colour::Red,
    );
    let cp = (z.small * 0.8).round() as i32;
    let cw = card.w as i32 - 2 * cp;
    let col = Column::fit(
        z,
        Face::Caps,
        words,
        cw as f32,
        (room - band as i32 - 2 * cp) as f32,
        z.title * 2.4,
        lines,
    );
    // The text is in the middle of the height of the card.
    let inner = (card.h as i32 - band as i32 - 2 * cp - 2) as f32;
    let top = (card.y + band as i32 + cp + 2) as f32 + (inner - col.height()).max(0.0) / 2.0;
    col.draw(d, card.x + cp, cw, top, Align::Left, (INK, INK, INK))
}

/// A book from the library. The cover is above the stamp with the date.
/// The card of the library has the title and the credits.
pub(crate) fn library(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(s, Colour::Yellow, Colour::Red);
    fill_ground(d, ground);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;
    let fills = label_fills(ground, s.paused);
    let due = clean(&s.due).map(|v| caps(&v));
    let cp = (z.small * 0.8).round() as i32;
    let words_for = |card_w: i32| {
        let inner = card_w - 2 * cp;
        let mut rows = credit_rows_for(s, &z, inner);
        rows.splice(0..0, series_row(s, &z, inner));
        Words {
            title: &s.title,
            second: None,
            rows,
        }
    };

    if d.portrait {
        let labels = Labels::fit(state(s), s.paused, &s.service, z.small, tw);
        labels.draw(d, m, tw, top, false, fills);
        let after = top + labels.height() + gap;
        // The card at the foot: the title, the rows and the stamp.
        let stamp_h = if due.is_some() {
            (z.small * 2.4).round() as i32
        } else {
            0
        };
        let words = words_for(tw);
        let probe = Column::fit(
            &z,
            Face::Caps,
            &words,
            (tw - 2 * cp) as f32,
            area as f32 * 0.3,
            z.title * 2.4,
            3,
        );
        let band = (z.small * 0.5).round() as i32;
        let text_h = probe.height().ceil() as i32;
        let card_h = band + 2 * cp + text_h + if stamp_h > 0 { stamp_h + cp } else { 0 } + 2;
        let card = Rect::new(m, bottom - card_h, tw as u32, card_h as u32);
        let text_part = Rect::new(card.x, card.y, card.w, (band + 2 * cp + text_h + 2) as u32);
        d.canvas.fill(card, PAPER);
        d.canvas.outline(card, 2, INK);
        library_card(d, &z, &words, text_part, 3, band + 2 * cp + text_h + 1);
        d.canvas.fill(
            Rect::new(card.x + 2, text_part.bottom() - 2, card.w - 4, 4),
            PAPER,
        );
        d.canvas.outline(card, 2, INK);
        if let Some(date) = &due {
            let style = Style::new(Font::Display, z.title).tracked(0.03);
            let sw = (text::width(style, &format!("DUE {date}")) + z.small * 1.6) as i32;
            let sw = sw.min(tw - 2 * cp);
            let r = Rect::new(
                card.right() - cp - sw,
                card.bottom() - cp - stamp_h,
                sw as u32,
                stamp_h as u32,
            );
            due_stamp(d, &z, r, date);
        }
        let room = card.y - gap - after;
        let (cw, ch) = cover_size(s, tw, room);
        let r = Rect::new((w - cw) / 2, after + (room - ch) / 2, cw as u32, ch as u32);
        d.canvas.fill(r.grow(3), PAPER);
        cover(d, s, r, ground);
        return;
    }

    // The left column: the cover, and the stamp below it.
    let lw = (w as f32 * 0.42) as i32;
    let stamp_least = (z.small * 2.3).round() as i32;
    let (side, stamp_h) = match &due {
        Some(_) => {
            let side = (area - gap - stamp_least).min(lw);
            (side, (area - gap - side).min((z.title * 3.2) as i32))
        }
        None => (area.min(lw), 0),
    };
    let used = side + if stamp_h > 0 { gap + stamp_h } else { 0 };
    let y = top + (area - used) / 2;
    let (cw, ch) = cover_size(s, side, side);
    let r = Rect::new(m, y + (side - ch) / 2, cw as u32, ch as u32);
    d.canvas.fill(r.grow(3), PAPER);
    cover(d, s, r, ground);
    if let Some(date) = &due {
        due_stamp(
            d,
            &z,
            Rect::new(m, y + side + gap, cw as u32, stamp_h as u32),
            date,
        );
    }
    // The right column: the labels, and the card.
    let x = m + cw + m;
    let cw = w - m - x;
    let labels = Labels::fit(state(s), s.paused, &s.service, z.small, cw);
    labels.draw(d, x, cw, y, false, fills);
    let card_y = y + labels.height() + gap;
    let card = Rect::new(x, card_y, cw as u32, (y + used - card_y).max(1) as u32);
    library_card(d, &z, &words_for(cw), card, 4, card.h as i32);
}

// ------------------------------------------------------------------ Paperback

/// A red disc with the number of the book, with its centre at (cx, cy).
fn book_disc(d: &mut Draw, z: &Sizes, cx: f32, cy: f32, part: &str) {
    let rad = z.small * 2.1;
    d.canvas.disc(cx, cy, rad + 2.0, PAPER);
    d.canvas.disc(cx, cy, rad, Colour::Red);
    let label = Style::new(Font::Bold, z.small).tracked(0.08);
    let big = Style::new(Font::Display, z.small * 2.0);
    let (st, t) = fit_line(big, part, rad * 1.5, z.small);
    let used = label.cap_height() + z.small * 0.35 + st.cap_height();
    let base = cy - used / 2.0 + label.cap_height();
    let x = (cx - rad) as i32;
    let w = (rad * 2.0) as i32;
    d.line(label, "BOOK", x, w, base, Align::Centre, PAPER);
    let base = base + z.small * 0.35 + st.cap_height();
    d.line(st, &t, x, w, base, Align::Centre, PAPER);
}

/// The paperback in a box of `max_w` × `max_h` at (`x`, `y`): the cover,
/// and a black band with the author. `centre` puts it in the middle of
/// the width. Returns the box of the book.
fn paperback_book(
    d: &mut Draw,
    s: &Spoken,
    z: &Sizes,
    (x, y): (i32, i32),
    (max_w, max_h): (i32, i32),
    centre: bool,
) -> Rect {
    let author = clean(&s.by);
    let pad = (z.small * 0.7).round() as i32;
    let band_h = if author.is_some() {
        2 * pad + (z.artist * 1.9) as i32
    } else {
        pad
    };
    let (cw, ch) = cover_size(s, max_w, max_h - band_h);
    let bx = if centre { x + (max_w - cw) / 2 } else { x };
    let book = Rect::new(bx, y, cw as u32, (ch + band_h) as u32);
    d.canvas.fill(book.grow(2), INK);
    let r = Rect::new(bx, y, cw as u32, ch as u32);
    cover(d, s, r, PAPER);
    if let Some(a) = &author {
        let text = format!("by {a}");
        let style = Style::new(Font::Bold, z.artist);
        let one = fit(style, &text, (cw - 2 * pad) as f32, 1, z.artist_min);
        let f = if cut(&one) {
            fit(
                style.with_px(z.artist_min),
                &text,
                (cw - 2 * pad) as f32,
                2,
                z.artist_min,
            )
        } else {
            one
        };
        let top = r.bottom() as f32 + (band_h as f32 - block_height(&f, 1.15)) / 2.0;
        d.lines(&f, bx + pad, cw - 2 * pad, top, 1.15, Align::Left, PAPER);
    }
    if let Some(part) = number(&s.part) {
        let rad = z.small * 2.1;
        book_disc(
            d,
            z,
            r.right() as f32 - rad * 0.9,
            r.bottom() as f32 - rad * 0.9,
            &part,
        );
    }
    book
}

/// A credit under a rule: a word in capitals, and the name below it.
/// Returns the height.
fn ruled_credit(d: &mut Draw, z: &Sizes, x: i32, w: i32, top: i32, word: &str, name: &str) -> i32 {
    d.canvas.fill(Rect::new(x, top, w as u32, 2), INK);
    let label = Style::new(Font::Bold, z.small).tracked(0.12);
    let base = top as f32 + z.small * 0.6 + label.cap_height();
    d.line(label, word, x, w, base, Align::Left, INK);
    let (st, t) = fit_line(
        Style::new(Font::Bold, z.artist),
        name,
        w as f32,
        z.artist_min,
    );
    d.line(st, &t, x, w, base + z.artist * 1.2, Align::Left, INK);
    ruled_credit_height(z)
}

fn ruled_credit_height(z: &Sizes) -> i32 {
    let label = Style::new(Font::Bold, z.small).tracked(0.12);
    (z.small * 0.6 + label.cap_height() + z.artist * 1.2 + z.small * 0.8).ceil() as i32
}

/// A paperback on white paper. The cover is on a black book with the
/// author. The title and the credits are beside it.
pub(crate) fn paperback(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    fill_ground(d, PAPER);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;
    let fills = (
        if s.paused {
            Colour::Red
        } else {
            Colour::Yellow
        },
        INK,
    );

    if d.portrait {
        let labels = Labels::fit(state(s), s.paused, &s.service, z.small, tw);
        labels.draw(d, m, tw, top, false, fills);
        let after = top + labels.height() + gap;
        let mut rows: Vec<String> = clean(&s.narrator)
            .map(|n| format!("Read by {n}"))
            .into_iter()
            .collect();
        rows.splice(0..0, clean(&s.series));
        let words = Words {
            title: &s.title,
            second: None,
            rows,
        };
        let col = Column::fit(
            &z,
            Face::Caps,
            &words,
            tw as f32,
            area as f32 * 0.3,
            z.title * 2.4,
            3,
        );
        let col_top = bottom as f32 - col.height();
        col.draw(d, m, tw, col_top, Align::Centre, (INK, INK, INK));
        let room = col_top as i32 - gap - after;
        let probe = paperback_size(s, &z, tw, room);
        paperback_book(
            d,
            s,
            &z,
            (m, after + (room - probe).max(0) / 2),
            (tw, room),
            true,
        );
        return;
    }

    // The book and the text are one group, in the middle of the height.
    // On a panel that is high for its width, the book is wider.
    let book_w = (w as f32 * 0.48) as i32;
    let book_h = paperback_size(s, &z, book_w, area);
    let top = top + (area - book_h).max(0) / 2;
    let book = paperback_book(d, s, &z, (m, top), (book_w, area), false);
    let x = book.right() + m;
    let cw = w - m - x;
    let labels = Labels::fit(state(s), s.paused, &s.service, z.small, cw);
    labels.draw(d, x, cw, top, false, fills);
    let after = top + labels.height() + gap;
    let foot = book.bottom().min(bottom);
    let credits: Vec<(&str, String)> = [
        clean(&s.narrator).map(|n| ("READ BY", n)),
        clean(&s.series).map(|n| ("SERIES", n)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let words = Words {
        title: &s.title,
        second: None,
        rows: Vec::new(),
    };
    // A credit goes away before the title loses letters.
    let each = ruled_credit_height(&z);
    let mut n = credits.len();
    let col = loop {
        let room = (foot - n as i32 * each - gap - after) as f32;
        let col = Column::fit(&z, Face::Caps, &words, cw as f32, room, z.title * 2.6, 4);
        if !col.cut() || n == 0 {
            break col;
        }
        n -= 1;
    };
    // With no credit, the title is in the middle of its room.
    let title_top = if n == 0 {
        after as f32 + ((foot - after) as f32 - col.height()).max(0.0) / 2.0
    } else {
        after as f32
    };
    col.draw(d, x, cw, title_top, Align::Left, (INK, INK, INK));
    let mut y = foot - n as i32 * each + (z.small * 0.8) as i32;
    for (word, name) in credits.iter().take(n) {
        y += ruled_credit(d, &z, x, cw, y, word, name);
    }
}

/// The height of the paperback in a box of `max_w` × `max_h`.
fn paperback_size(s: &Spoken, z: &Sizes, max_w: i32, max_h: i32) -> i32 {
    let pad = (z.small * 0.7).round() as i32;
    let band_h = if clean(&s.by).is_some() {
        2 * pad + (z.artist * 1.9) as i32
    } else {
        pad
    };
    cover_size(s, max_w, max_h - band_h).1 + band_h
}

// -------------------------------------------------------------- Off the shelf

const SPINE_INKS: [Colour; 6] = [
    Colour::Yellow,
    Colour::Red,
    Colour::White,
    Colour::Green,
    Colour::Black,
    Colour::Blue,
];
const SPINE_HEIGHTS: [f32; 6] = [0.9, 1.0, 0.84, 0.95, 0.88, 0.97];

/// One spine on the shelf: a field of one ink with two bands, and the
/// title of the book from top to bottom.
fn spine(d: &mut Draw, z: &Sizes, r: Rect, ink: Colour, title: Option<&str>) {
    d.canvas.fill(r, INK);
    d.canvas
        .fill(Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 2), ink);
    let fg = text_on(ink);
    let band = (r.h as f32 * 0.07) as i32;
    for y in [r.y + band, r.bottom() - band] {
        d.canvas.fill(Rect::new(r.x + 2, y, r.w - 4, 3), fg);
    }
    let Some(title) = title else {
        return;
    };
    let thick = r.w as i32 - 8;
    let len = r.h as i32 - 4 * band;
    let px = (thick as f32 * 0.62).clamp(z.small, z.title);
    let (style, text) = fit_line(
        Style::new(Font::Bold, px),
        &caps(title),
        len as f32,
        z.small,
    );
    // A title that is too long for the spine does not show: a row of
    // cut titles has no use.
    if text.ends_with('…') {
        return;
    }
    d.spine_run(style, &text, r.x + 4, r.y + 2 * band, len, thick, fg);
}

/// A shelf of books. The book that plays has its cover to the front.
/// The title is across the top.
pub(crate) fn shelf(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(s, Colour::Blue, Colour::Blue);
    let fg = text_on(ground);
    fill_ground(d, ground);
    let (top, bottom) = (m, h - m);
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;

    // The foot: the labels at the right, and the credits beside them.
    // In landscape the author has a place at the left of the labels. A
    // usual state goes away before the author goes away.
    let row = Style::new(Font::Text, z.small);
    let author = clean(&s.by).map(|a| format!("by {a}"));
    // The service keeps its letters: an author that is too long for the
    // place does not get it.
    let service_w = crate::small_music::tag_width(&caps(&s.service), z.small);
    let keep = match &author {
        Some(a) if !d.portrait => text::width(row, a).ceil() as i32 + gap,
        _ => 0,
    };
    let keep = if keep + service_w <= tw { keep } else { 0 };
    let labels = Labels::fit(state(s), s.paused, &s.service, z.small, tw - keep);
    let ly = bottom - labels.height();
    let fills = label_fills(ground, s.paused);
    let drawn = labels.draw(d, m + keep, tw - keep, ly, true, fills);
    let credits = credit_rows(s);
    let mut foot_top = ly;
    if d.portrait {
        // The credits are above the labels, one to a line.
        for c in credits.iter().rev() {
            let base = foot_top as f32 - z.small * 0.7;
            let t = text::ellipsize(row, c, tw as f32);
            d.line(row, &t, m, tw, base, Align::Right, fg);
            foot_top = (base - row.cap_height()) as i32;
        }
    } else {
        // The author is beside the labels, on the line of the service.
        let room = drawn.x - gap - m;
        let forms: Vec<String> = clean(&s.by)
            .map(|a| vec![format!("Written by {a}"), format!("by {a}")])
            .unwrap_or_default();
        if let Some(c) = forms.iter().find(|c| text::width(row, c) <= room as f32) {
            let tag_h = z.small * 1.9;
            let base = bottom as f32 - (tag_h - row.cap_height()) / 2.0;
            d.line(row, c, m, room, base, Align::Left, fg);
        }
    }

    // The title: more lines before it loses letters.
    let title = caps(&s.title);
    let big = Face::Caps.style(h as f32 * 0.3);
    let steps: [(f32, usize); 3] = if d.portrait {
        [(0.15, 2), (0.2, 3), (0.26, 4)]
    } else {
        [(0.22, 2), (0.28, 3), (0.34, 4)]
    };
    let fit_head =
        |room: f32, lines: usize| fit_box(big, &title, tw as f32 - 4.0, room, lines, 0.9, z.title);
    let mut head = None;
    for (share, lines) in steps {
        let f = fit_head(h as f32 * share, lines);
        let complete = !cut(&f);
        head = Some(f);
        if complete {
            break;
        }
    }
    let mut head = head.expect("a step");

    // The shelf, the cover and the spines. The spines are not much
    // higher than the cover: the title gets the room that stays.
    let board_t = (z.small * 0.45).round().max(5.0) as i32;
    let board_y = foot_top - gap - board_t;
    let board_ink = if ground == INK { PAPER } else { INK };
    d.canvas
        .fill(Rect::new(0, board_y, w as u32, board_t as u32), board_ink);
    let after_title = z.title * 0.55;
    let least_top = top as f32 + block_height(&head, 0.9) + after_title;
    let most = (board_y as f32 - least_top).max(1.0) as i32;
    let share = if d.portrait { 0.7 } else { 0.46 };
    let (cw, ch) = cover_size(s, (tw as f32 * share) as i32, most - 3);
    let sh = most.min((ch as f32 * 1.25) as i32);
    let room = (board_y - sh) as f32 - after_title - top as f32;
    let larger = fit_head(room, head.lines.len().max(3));
    if !cut(&larger) && larger.style.px > head.style.px {
        head = larger;
    }
    let align = if d.portrait {
        Align::Centre
    } else {
        Align::Left
    };
    let title_top = top as f32 + (room - block_height(&head, 0.9)).max(0.0) / 2.0;
    d.lines(&head, m, tw, title_top, 0.9, align, fg);

    let r = Rect::new(w - m - cw - 3, board_y - ch - 3, cw as u32, ch as u32);
    d.canvas.fill(r.grow(3), PAPER);
    cover(d, s, r, ground);
    let avail = r.x - 3 - gap - m;
    let n = ((avail as f32 / (z.title * 1.9)).floor() as i32).clamp(1, 6);
    let sw = avail / n;
    for i in 0..n as usize {
        let hgt = (sh as f32 * SPINE_HEIGHTS[i % 6]) as i32;
        let mut ink = SPINE_INKS[i % 6];
        if ink == ground {
            ink = PAPER;
        }
        let book = s.shelf.get(i).map(|b| b.title.as_str());
        spine(
            d,
            &z,
            Rect::new(m + i as i32 * sw, board_y - hgt, sw as u32, hgt as u32),
            ink,
            book,
        );
    }
}

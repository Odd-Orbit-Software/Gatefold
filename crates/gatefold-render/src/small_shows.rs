//! On air and Archive tape for the small panels: the two podcast layouts
//! that are not a listing or a ticket.
//!
//! Each layout keeps the one idea of its 13.3" layout, in a new
//! arrangement for the size:
//!
//! - On air: the sign of a radio studio. It has a light and the words ON
//!   AIR when the episode plays. It has no light and the word PAUSED
//!   when the episode is paused.
//! - Archive tape: a reel of tape behind the card of its box. The card
//!   has the show art and the typed rows of an archive. The title is
//!   across the top, on white.
//!
//! The drawings are flat. The sizes come from [`Sizes`].

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::small::Sizes;
use crate::small_kit::{
    Column, Face, Labels, Words, best_plan, first_fit, row_style, service_line,
};
use crate::small_music::{cut, tag, tag_width};
use crate::spoken::{Spoken, clean, cover_title, date, number};
use crate::text::{self, Font, Style, block_height, caps, fit, fit_box, fit_line};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// One ink from the art. Never white or black: the scenes need a field
/// of colour. `not` is an ink that the scene uses for a drawing.
fn ink_of(s: &Spoken, fallback: Colour, not: Colour) -> Colour {
    match s.art.as_ref().and_then(crate::ink::main_ink) {
        Some(c) if c != PAPER && c != INK && c != not => c,
        _ => fallback,
    }
}

/// The number and the date of the episode, from the longest form:
/// "EPISODE 48 · 18 DECEMBER 2026", then a short month, then "EP".
fn episode_forms(s: &Spoken) -> Vec<String> {
    let n = number(&s.episode);
    let day = date(s);
    let join = |word: &str, long: bool| {
        let parts: Vec<String> = [
            n.as_ref().map(|n| format!("{word} {n}")),
            day.as_ref().map(|(d, month, year)| {
                let month = caps(month);
                let month = if long { &month[..] } else { &month[..3] };
                format!("{d} {month} {year}")
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        parts.join(" · ")
    };
    let mut forms = vec![
        join("EPISODE", true),
        join("EPISODE", false),
        join("EP", false),
    ];
    forms.dedup();
    forms.retain(|f| !f.is_empty());
    forms
}

/// The show art in `r`, with a white edge.
fn show_art(d: &mut Draw, s: &Spoken, r: Rect, ground: Colour) {
    let ink = if ground == Colour::Red {
        Colour::Blue
    } else {
        Colour::Red
    };
    d.canvas.fill(r.grow(3), PAPER);
    d.art_or_title(s.art.as_ref(), r, ink, &cover_title(s));
    d.keep(r);
}

// --------------------------------------------------------------------- On air

/// The sign of the studio in `r`. With a light: ON AIR in red on yellow.
/// With no light: PAUSED in white on black.
fn sign(d: &mut Draw, r: Rect, paused: bool) {
    let rad = r.h as f32 * 0.12;
    shapes::round_rect(&mut d.canvas, r, rad, INK);
    shapes::round_ring(&mut d.canvas, r, rad, 2, PAPER);
    let inset = (r.h as f32 * 0.14).round() as i32;
    let panel = Rect::new(
        r.x + inset,
        r.y + inset,
        r.w - 2 * inset as u32,
        r.h - 2 * inset as u32,
    );
    let (word, ink) = if paused {
        shapes::round_ring(&mut d.canvas, panel, rad * 0.5, 2, PAPER);
        ("PAUSED", PAPER)
    } else {
        shapes::round_rect(&mut d.canvas, panel, rad * 0.5, Colour::Yellow);
        shapes::round_ring(&mut d.canvas, panel, rad * 0.5, 3, Colour::Red);
        ("ON AIR", Colour::Red)
    };
    let cap = Style::new(Font::Display, 100.0).cap_height() / 100.0;
    let px = panel.h as f32 * 0.56 / cap;
    let style = Style::new(Font::Display, px).tracked(0.06);
    let (st, t) = fit_line(style, word, panel.w as f32 * 0.86, px * 0.4);
    let base = panel.y as f32 + (panel.h as f32 + st.cap_height()) / 2.0;
    d.line(st, &t, panel.x, panel.w as i32, base, Align::Centre, ink);
}

/// A radio studio. The show art is above the sign. The title of the
/// episode is the hero, with the show below it.
pub(crate) fn on_air(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(s, Colour::Blue, Colour::Yellow);
    let fg = text_on(ground);
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.1).round() as i32;
    let show = clean(&s.by);
    let words = |w: i32| Words {
        title: &s.title,
        second: show.as_deref(),
        rows: first_fit(&episode_forms(s), row_style(&z), w as f32)
            .into_iter()
            .collect(),
    };
    let sign_least = (z.title * 2.0).round() as i32;
    let sign_most = (z.title * 3.0).round() as i32;

    if d.portrait {
        let sign_h = (z.title * 1.9).round() as i32;
        let sign_w = (tw as f32 * 0.72) as i32;
        sign(
            d,
            Rect::new((w - sign_w) / 2, top, sign_w as u32, sign_h as u32),
            s.paused,
        );
        let after = top + sign_h + gap;
        let service_h = Style::new(Font::Bold, z.small).cap_height().ceil() as i32;
        // The art becomes smaller before the episode row goes away.
        let plans = [0.3, 0.36, 0.42].map(|share| {
            let room = area as f32 * share;
            let col = Column::fit(
                &z,
                Face::Caps,
                &words(tw),
                tw as f32,
                room,
                z.title * 2.4,
                3,
            );
            ((), col)
        });
        let ((), col) = best_plan(plans.into());
        let text_h = col.height().ceil() as i32 + gap + service_h;
        let room = bottom - text_h - gap - after;
        let side = room.min(tw).max(0);
        let slot = Rect::new(
            (w - side) / 2,
            after + (room - side) / 2,
            side as u32,
            side as u32,
        );
        show_art(d, s, slot, ground);
        col.draw(
            d,
            m,
            tw,
            (bottom - text_h) as f32,
            Align::Centre,
            (fg, fg, fg),
        );
        service_line(d, &s.service, &z, m, tw, bottom as f32, Align::Centre, fg);
        return;
    }

    // The left column: the show art, and the sign below it.
    let side = (area - gap - sign_least)
        .min((w as f32 * 0.42) as i32)
        .max(0);
    let sign_h = (area - gap - side).clamp(sign_least, sign_most);
    let y = top + (area - side - gap - sign_h) / 2;
    let slot = Rect::new(m, y, side as u32, side as u32);
    show_art(d, s, slot, ground);
    sign(
        d,
        Rect::new(m, slot.bottom() + gap, side as u32, sign_h as u32),
        s.paused,
    );
    // The right column: the text, and the service at the foot.
    let x = slot.right() + m;
    let cw = w - m - x;
    // The text and the service are one group, in the middle of the
    // height of the left column.
    let service_h = Style::new(Font::Bold, z.small).cap_height();
    let between = z.small * 1.4;
    let all = (side + gap + sign_h) as f32;
    let room = all - service_h - between;
    let col = Column::fit(
        &z,
        Face::Caps,
        &words(cw),
        cw as f32,
        room,
        z.title * 2.8,
        4,
    );
    let used = col.height() + between + service_h;
    let col_top = y as f32 + (all - used).max(0.0) / 2.0;
    let base = col.draw(d, x, cw, col_top, Align::Left, (fg, fg, fg));
    let foot = base + between + service_h;
    service_line(d, &s.service, &z, x, cw, foot, Align::Left, fg);
}

// --------------------------------------------------------------- Archive tape

/// A flat reel of tape: a white flange with three openings, and the hub.
fn reel(d: &mut Draw, cx: f32, cy: f32, r: f32, field: Colour) {
    d.canvas.disc(cx, cy, r, INK);
    d.canvas.disc(cx, cy, r * 0.965, PAPER);
    // The tape on the hub shows through the openings.
    for i in 0..3 {
        let a = std::f32::consts::TAU * (i as f32 / 3.0) - std::f32::consts::FRAC_PI_2;
        let (ox, oy) = (cx + a.cos() * r * 0.58, cy + a.sin() * r * 0.58);
        d.canvas.disc(ox, oy, r * 0.27, INK);
        d.canvas.disc(ox, oy, r * 0.27 - 2.0, field);
    }
    d.canvas.disc(cx, cy, r * 0.24, INK);
    d.canvas.disc(cx, cy, r * 0.13, PAPER);
    for i in 0..3 {
        let a = std::f32::consts::TAU * (i as f32 / 3.0) + std::f32::consts::FRAC_PI_2;
        d.canvas.disc(
            cx + a.cos() * r * 0.07,
            cy + a.sin() * r * 0.07,
            (r * 0.025).max(1.5),
            INK,
        );
    }
}

/// The typed rows of the card: a word in red, and its value below it.
fn typed_rows(s: &Spoken) -> Vec<(&'static str, String)> {
    [
        clean(&s.by).map(|v| ("PROGRAMME", v)),
        number(&s.episode).map(|v| ("NUMBER", v)),
        date(s).map(|(day, month, year)| ("DATE", format!("{day} {month} {year}"))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The date with a short month, for a narrow column.
fn short_date(s: &Spoken) -> Option<String> {
    date(s).map(|(day, month, year)| format!("{day} {} {year}", &month[..3]))
}

/// The styles of a typed row for a column of `w`: the word and its value.
/// The words have less letter space in a narrow column.
fn typed_styles(z: &Sizes, w: i32) -> (Style, Style) {
    let word = [0.1, 0.04, 0.0]
        .map(|t| Style::new(Font::Bold, z.small).tracked(t))
        .into_iter()
        .find(|st| text::width(*st, "PROGRAMME") <= w as f32 - z.small * 0.5)
        .unwrap_or(Style::new(Font::Bold, z.small));
    (word, Style::new(Font::Text, z.small))
}

/// The typed rows for a column of `w` × `h`. If the rows do not all have
/// room, the number and the date are one row (EPISODE): a shorter form
/// comes before a row goes away.
fn typed_for(
    s: &Spoken,
    z: &Sizes,
    w: i32,
    h: f32,
    g: f32,
) -> Vec<(&'static str, text::Fitted, f32)> {
    let full = typed_fitted(s, z, w, typed_rows(s));
    if typed_count(&full, g, h).0 == full.len() {
        return full;
    }
    let (Some(n), Some(day)) = (number(&s.episode), short_date(s)) else {
        return full;
    };
    let rows = [
        clean(&s.by).map(|v| ("PROGRAMME", v)),
        Some(("EPISODE", format!("{n} · {day}"))),
    ];
    let compact = typed_fitted(s, z, w, rows.into_iter().flatten().collect());
    let whole = compact
        .iter()
        .all(|(_, f, _)| !f.lines.iter().any(|l| l.ends_with('…')));
    if whole { compact } else { full }
}

/// The rows for a column of `w`, each with its height.
fn typed_fitted(
    s: &Spoken,
    z: &Sizes,
    w: i32,
    rows: Vec<(&'static str, String)>,
) -> Vec<(&'static str, text::Fitted, f32)> {
    let (word, value) = typed_styles(z, w);
    rows.into_iter()
        .map(|(label, text)| {
            let lines = if label == "PROGRAMME" { 2 } else { 1 };
            let text = match short_date(s).filter(|_| label == "DATE") {
                Some(short) if text::width(value, &text) > w as f32 => short,
                _ => text,
            };
            let f = fit(value, &text, w as f32, lines, z.small);
            let height = word.cap_height() + z.small * 0.55 + block_height(&f, 1.25);
            (label, f, height)
        })
        .collect()
}

/// The usual distance between two typed rows.
fn typed_gap(z: &Sizes) -> f32 {
    z.small * 0.8
}

/// The smallest distance between two typed rows, for a card that has no
/// room for its rows with the usual distance.
fn typed_tight(z: &Sizes) -> f32 {
    z.small * 0.4
}

/// The number of typed rows that have room in `h`, and their height.
fn typed_count(rows: &[(&'static str, text::Fitted, f32)], g: f32, h: f32) -> (usize, f32) {
    let mut used = 0.0;
    let mut n = 0;
    for (_, _, height) in rows {
        let next = used + height + g;
        if next > h {
            break;
        }
        used = next;
        n += 1;
    }
    (n, used)
}

/// The typed rows in `r`, as the rows of a ruled card. The rows use the
/// height: each one has a cell with a rule above it. A row that has no
/// room goes away, from the last row.
fn typed_block(d: &mut Draw, s: &Spoken, z: &Sizes, r: Rect) {
    let (x, w) = (r.x, r.w as i32);
    let (word, _) = typed_styles(z, w);
    // The rows come nearer to each other before a row goes away.
    let h = r.h as f32;
    let usual = typed_for(s, z, w, h, typed_gap(z));
    let g = if typed_count(&usual, typed_gap(z), h).0 == usual.len() {
        typed_gap(z)
    } else {
        typed_tight(z)
    };
    let rows = typed_for(s, z, w, h, g);
    let (n, used) = typed_count(&rows, g, h);
    if n == 0 {
        return;
    }
    // A cell is not higher than 1.6 times its text. The room that then
    // stays is above and below the rows.
    let spare = ((r.h as f32 - used) / n as f32).min(z.small * 1.6);
    let cells: f32 = used + spare * n as f32;
    let mut top = r.y as f32 + (r.h as f32 - cells) / 2.0;
    for (label, f, height) in rows.iter().take(n) {
        let cell = height + g + spare;
        d.canvas
            .fill(Rect::new(x, top.round() as i32, w as u32, 2), INK);
        let base = top + (cell - height) / 2.0 + word.cap_height() + 1.0;
        d.line(word, label, x, w, base, Align::Left, Colour::Red);
        d.lines(f, x, w, base + z.small * 0.55, 1.25, Align::Left, INK);
        top += cell;
    }
    d.canvas
        .fill(Rect::new(x, top.round() as i32, w as u32, 2), INK);
}

/// The rows column of the card in `r`: the state label, the typed rows
/// and the service label. A usual state goes away before a typed row
/// goes away. PAUSED never goes away.
fn card_rows(d: &mut Draw, s: &Spoken, z: &Sizes, r: Rect) {
    let state = if s.paused { "PAUSED" } else { "NOW LISTENING" };
    let tag_h = (z.small * 1.9).round() as i32;
    let mut gap = (z.small * 0.6) as i32;
    let (x, w) = (r.x, r.w as i32);
    let with_state = (r.h as i32 - 2 * (tag_h + gap)) as f32;
    let rows = typed_for(s, z, w, with_state, typed_gap(z));
    let all = typed_count(&rows, typed_gap(z), with_state).0 == rows.len();
    let shows = s.paused || (all && tag_width(state, z.small) <= w);
    if s.paused && !all {
        // PAUSED stays. The labels come nearer to the rows.
        gap = (z.small * 0.3) as i32;
    }
    let mut y = r.y;
    if shows {
        let fill = if s.paused { Colour::Red } else { INK };
        tag(d, state, z.small, x, w, y, false, fill);
        y += tag_h + gap;
    }
    let foot = r.bottom() - tag_h;
    tag(
        d,
        &caps(&s.service),
        z.small,
        x,
        w,
        foot,
        false,
        Colour::Green,
    );
    let room = (foot - gap - y).max(0);
    typed_block(d, s, z, Rect::new(x, y, r.w, room as u32));
}

/// A tape from the archive. The title is across the top, on white. A
/// reel of tape is behind the card of its box.
pub(crate) fn archive_tape(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let field = ink_of(s, Colour::Red, Colour::Yellow);
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    let tw = w - 2 * m;
    // The title: more lines before it loses letters.
    let title = caps(&s.title);
    let big = Face::Caps.style(h as f32 * 0.3);
    let steps: [(f32, usize); 3] = if d.portrait {
        [(0.16, 2), (0.22, 3), (0.28, 4)]
    } else {
        [(0.24, 2), (0.3, 3), (0.36, 4)]
    };
    let mut head = None;
    for (share, lines) in steps {
        let f = fit_box(
            big,
            &title,
            tw as f32 - 4.0,
            h as f32 * share,
            lines,
            0.9,
            z.title,
        );
        let complete = !cut(&f);
        head = Some(f);
        if complete {
            break;
        }
    }
    let head = head.expect("a step");
    let base = d.lines(&head, m, tw, m as f32, 0.9, Align::Left, INK);
    let field_top = (base + z.title * 0.5).round() as i32;
    d.canvas.fill(
        Rect::new(0, field_top, w as u32, (h - field_top) as u32),
        field,
    );
    let pad = (z.small * 0.9).round() as i32;
    let (top, bottom) = (field_top + pad, h - m.min(pad * 2));
    let inner = bottom - top;
    let cp = (z.small * 0.7).round() as i32;
    let rows_least = (z.small * 8.0) as i32;

    if d.portrait {
        // The card is at the foot: the art with the typed rows beside
        // it, and the two labels in a row below them. The reel is above
        // the card, behind it. The reel gets the room that the card does
        // not use: the rows do not go away for the reel.
        let art = ((tw as f32 * 0.44) as i32).min(inner / 2);
        let rows_w = tw - 3 * cp - art;
        let labels = Labels::fit(
            if s.paused { "PAUSED" } else { "NOW LISTENING" },
            s.paused,
            &s.service,
            z.small,
            tw - 2 * cp,
        );
        // The reel keeps a quarter of the room, or more.
        let most = inner * 3 / 4 - 3 * cp - labels.height();
        let rows = typed_for(s, &z, rows_w, most as f32, typed_gap(&z));
        let (_, used) = typed_count(&rows, typed_gap(&z), most as f32);
        let body = art.max(used.ceil() as i32);
        let card_h = body + 3 * cp + labels.height();
        let card = Rect::new(m, bottom - card_h, tw as u32, card_h as u32);
        let above = card.y - top;
        let rad = (above as f32 * 0.62).min(tw as f32 * 0.5);
        reel(d, w as f32 / 2.0, top as f32 + rad, rad, field);
        d.canvas.fill(card, Colour::Yellow);
        d.canvas.outline(card, 2, INK);
        let slot = Rect::new(
            card.x + cp,
            card.y + cp + (body - art) / 2,
            art as u32,
            art as u32,
        );
        d.art_or_title(s.art.as_ref(), slot, Colour::Blue, &cover_title(s));
        d.keep(slot);
        let x = slot.right() + cp;
        typed_block(
            d,
            s,
            &z,
            Rect::new(x, card.y + cp, rows_w as u32, body as u32),
        );
        let fills = (if s.paused { Colour::Red } else { INK }, Colour::Green);
        let ly = card.bottom() - cp - labels.height();
        labels.draw(d, card.x + cp, tw - 2 * cp, ly, false, fills);
        return;
    }

    let rad = inner as f32 / 2.0;
    reel(d, m as f32 + rad, top as f32 + rad, rad, field);
    let card_x = m + (rad * 0.8) as i32;
    let card = Rect::new(card_x, top, (w - m - card_x) as u32, inner as u32);
    d.canvas.fill(card, Colour::Yellow);
    d.canvas.outline(card, 2, INK);
    let art = (inner - 2 * cp)
        .min(card.w as i32 - 3 * cp - rows_least)
        .max(0);
    let slot = Rect::new(card.x + cp, card.y + cp, art as u32, art as u32);
    d.art_or_title(s.art.as_ref(), slot, Colour::Blue, &cover_title(s));
    d.keep(slot);
    let x = slot.right() + cp;
    card_rows(
        d,
        s,
        &z,
        Rect::new(
            x,
            card.y + cp,
            (card.right() - cp - x) as u32,
            (inner - 2 * cp) as u32,
        ),
    );
}

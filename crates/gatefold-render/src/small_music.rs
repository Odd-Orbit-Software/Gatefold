//! Tour Bill, Centre Label and Riso Print for the small panels.
//!
//! Each layout has the spirit of its 13.3" layout, but it is not a copy at
//! a smaller scale. A small panel has room for the cover, the title, the
//! artist, the state and one or two more lines. Thus each layout keeps the
//! one idea that makes it different:
//!
//! - Tour Bill: a gig poster. The title is across the full width in very
//!   large capitals, on one ink. A band at the foot has the service.
//! - Centre Label: a record half out of its sleeve, on one ink. The title
//!   is at the right, below the record.
//! - Riso Print: white paper, a frame out of register and a title in two
//!   inks.
//!
//! The sizes come from [`Sizes`], as for Standard.

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::{self, text_on};
use crate::nowplaying::{Align, Draw, Scene, cover_in, cover_ink, riso_inks, two_ink_lines};
use crate::small::{Sizes, state_line, state_rows};
use crate::text::{self, Fitted, Font, Style, block_height, caps, fit, fit_box, fit_line};

/// The very large condensed capitals.
fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.01)
}

/// A title in the largest capitals that fit in `width` × `height`, in at
/// most `lines` lines.
fn headline(text: &str, width: f32, height: f32, lines: usize, min_px: f32) -> Fitted {
    let cap = display(100.0).cap_height() / 100.0;
    let start = (height / cap).max(min_px);
    // The ink of a heavy letter can be 1 or 2 pixels wider than its
    // advance. The box is narrower by that, so no ink is in the margin.
    fit_box(
        display(start),
        text,
        width - 4.0,
        height,
        lines,
        0.9,
        min_px,
    )
}

/// True if the last line of the text has "…": a part of the text is not
/// there.
pub(crate) fn cut(f: &Fitted) -> bool {
    f.lines.last().is_some_and(|l| l.ends_with('…'))
}

/// As `headline`, but with the smallest number of lines that keeps the
/// capitals large: "HARBOUR LIGHTS" is one line across a wide panel, and
/// two lines on a narrow panel.
fn poster_title(text: &str, width: f32, height: f32, lines: usize, min_px: f32) -> Fitted {
    let most = headline(text, width, height, lines, min_px);
    for n in 1..lines {
        let f = headline(text, width, height, n, min_px);
        if !cut(&f) && f.style.px >= most.style.px * 0.85 {
            return f;
        }
    }
    most
}

/// How the rows of a list show a value. The panel size gives the form, so
/// a list has the same form for each track.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RowForm {
    /// The label, then the value below it in the size of the artist.
    Large,
    /// The label, then the value below it in the smallest size.
    Stacked,
    /// The value at the right of its label, in the smallest size.
    Inline,
}

impl RowForm {
    /// The largest form with which two rows fit in `room`.
    fn for_room(s: &Sizes, room: f32) -> Self {
        [Self::Large, Self::Stacked]
            .into_iter()
            .find(|f| f.height(s, 2) <= room)
            .unwrap_or(Self::Inline)
    }

    fn label(s: &Sizes) -> Style {
        display(s.small * 1.25).tracked(0.04)
    }

    fn value(self, s: &Sizes) -> Style {
        match self {
            Self::Large => Style::new(Font::Bold, s.artist),
            _ => Style::new(Font::Text, s.small),
        }
    }

    /// From a label to the baseline of its value, then to the next label.
    fn steps(self, s: &Sizes) -> (f32, f32) {
        match self {
            Self::Large => (s.artist * 1.25, s.artist * 1.1),
            _ => (s.small * 1.25, s.small * 1.1),
        }
    }

    /// From the top of the first label to the last baseline.
    fn height(self, s: &Sizes, n: usize) -> f32 {
        let cap = Self::label(s).cap_height();
        let more = n.saturating_sub(1) as f32;
        match self {
            Self::Inline => cap + more * s.small * 1.7,
            _ => {
                let (inner, outer) = self.steps(s);
                n as f32 * (cap + inner) + more * outer
            }
        }
    }
}

/// The rows of a list, from the bottom: a short label in capitals and a
/// value. `base` is the baseline of the last row. A row that would go
/// above `limit` is not drawn: the first rows go away first.
#[allow(clippy::too_many_arguments)]
fn rows(
    d: &mut Draw,
    rows: &[(&str, &str)],
    s: &Sizes,
    form: RowForm,
    x: i32,
    w: i32,
    base: f32,
    limit: f32,
    label_ink: Colour,
    ink: Colour,
) {
    let (label, value) = (RowForm::label(s), form.value(s));
    let n = (0..=rows.len())
        .rev()
        .find(|&n| form.height(s, n) <= base - limit)
        .unwrap_or(0);
    let shown = &rows[rows.len() - n..];
    if form == RowForm::Inline {
        let lw = shown
            .iter()
            .map(|(l, _)| text::width(label, l))
            .fold(0.0, f32::max) as i32
            + (s.small * 0.7) as i32;
        let (step, lead) = (s.small * 1.7, s.small * 1.2);
        let vw = (w - lw) as f32;
        // A long value gets a second line before it gets "…", if the rows
        // then fit in the room.
        let wrapped: Vec<Fitted> = shown
            .iter()
            .map(|(_, v)| fit(value, v, vw, 2, s.small))
            .collect();
        let more: f32 = wrapped
            .iter()
            .map(|f| (f.lines.len() - 1) as f32 * lead)
            .sum();
        let wrap = form.height(s, n) + more <= base - limit;
        let mut y = base;
        for ((l, v), f) in shown.iter().zip(&wrapped).rev() {
            let one = [text::ellipsize(value, v, vw)];
            let lines: &[String] = if wrap { &f.lines } else { &one };
            let first = y - lead * (lines.len() - 1) as f32;
            d.line(label, l, x, lw, first, Align::Left, label_ink);
            for (i, line) in lines.iter().enumerate() {
                let y = first + lead * i as f32;
                d.line(value, line, x + lw, w - lw, y, Align::Left, ink);
            }
            y = first - step;
        }
        return;
    }
    let (inner, outer) = form.steps(s);
    let mut y = base;
    for (l, v) in shown.iter().rev() {
        // A long value becomes smaller before it gets "…".
        let (style, v) = fit_line(value, v, w as f32, s.small);
        d.line(style, &v, x, w, y, Align::Left, ink);
        d.line(label, l, x, w, y - inner, Align::Left, label_ink);
        y -= inner + label.cap_height() + outer;
    }
}

/// The next track at the right of a column: NEXT, then the title below it
/// in a maximum of two lines.
struct NextBlock {
    label: Style,
    value: Fitted,
    gap: f32,
}

impl NextBlock {
    /// The title is in the size of the artist if the block then fits in
    /// `room`. If not, it is in the smallest size. `None`: no room.
    fn fit(s: &Sizes, title: &str, width: f32, room: f32) -> Option<Self> {
        let label = RowForm::label(s);
        [
            Style::new(Font::Bold, s.artist),
            Style::new(Font::Text, s.small),
        ]
        .into_iter()
        .map(|style| Self {
            label,
            value: fit(style, title, width, 2, s.small.min(style.px)),
            gap: style.px * 0.5,
        })
        .find(|b| b.height() <= room)
    }

    fn height(&self) -> f32 {
        self.label.cap_height() + self.gap + block_height(&self.value, 1.2)
    }

    fn draw(&self, d: &mut Draw, x: i32, w: i32, top: f32, ink: Colour) {
        let base = top + self.label.cap_height();
        d.line(self.label, "NEXT", x, w, base, Align::Right, ink);
        d.lines(&self.value, x, w, base + self.gap, 1.2, Align::Right, ink);
    }
}

// ----------------------------------------------------------------- Tour Bill

/// A gig poster. The ground is one solid ink from the cover. The title is
/// across the full width in very large condensed capitals. The cover and
/// the artist are below it. A band at the foot has the service, as the
/// venue strip of a bill does.
pub(crate) fn tour_bill(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let s = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = s.margin;
    let ground = cover_ink(scene, Colour::Black);
    let fg = text_on(ground);
    // The second ink for the artist: the same rule as the 13.3" layout.
    let second = match ground {
        Colour::Red | Colour::Blue | Colour::Green | Colour::Black => Colour::Yellow,
        _ => Colour::Red,
    };
    let band_ink = if ground == Colour::Black {
        Colour::Yellow
    } else {
        Colour::Black
    };
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let tw = w - 2 * m;

    // The band: the service at the left, and PAUSED at the right.
    let venue = display(s.small * 1.5).tracked(0.04);
    let band_h = (venue.cap_height() * 2.3).round() as i32;
    let band = Rect::new(0, h - band_h, w as u32, band_h as u32);
    d.canvas.fill(band, band_ink);
    let on_band = text_on(band_ink);
    let base = band.y as f32 + (band_h as f32 + venue.cap_height()) / 2.0;
    let paused_w = if scene.paused {
        text::width(venue, "PAUSED") + s.small
    } else {
        0.0
    };
    let service = text::ellipsize(venue, &caps(&scene.service), tw as f32 - paused_w);
    d.line(venue, &service, m, tw, base, Align::Left, on_band);
    if scene.paused {
        d.line(venue, "PAUSED", m, tw, base, Align::Right, on_band);
    }

    // The title: two lines in landscape, three in portrait, and four on a
    // tall portrait panel.
    let tall = d.portrait && h * 2 >= w * 3;
    let (share, lines, align) = match (d.portrait, tall) {
        (true, true) => (0.25, 4, Align::Centre),
        (true, false) => (0.25, 3, Align::Centre),
        _ => (0.32, 2, Align::Left),
    };
    let title = poster_title(
        &caps(&scene.now.title),
        tw as f32,
        h as f32 * share,
        lines,
        s.title,
    );
    let after_title = s.title * 0.55;
    let title_base = d.lines(&title, m, tw, m as f32, 0.9, align, fg);
    let top = (title_base + after_title).round() as i32;
    // The lowest position of that edge, with a title that fills its box.
    let top_low = m + (h as f32 * share + after_title).round() as i32;
    let bottom = band.y - m;
    let artist_style = Style::new(Font::Bold, s.title);
    // With no cover, the ground is black: the slot is white.
    let empty = Colour::White;

    if d.portrait {
        // The cover in the centre, and the artist below it at a fixed
        // position. A tall panel also has room for the next track.
        let label = RowForm::label(&s);
        let value = Style::new(Font::Text, s.small);
        let mut artist_base = bottom as f32;
        if tall {
            if let Some(n) = &scene.next {
                let lw = text::width(label, "NEXT") + s.small * 0.7;
                let t = text::ellipsize(value, &n.title, tw as f32 - lw);
                let x = m + ((tw as f32 - lw - text::width(value, &t)) / 2.0) as i32;
                d.line(label, "NEXT", x, tw, bottom as f32, Align::Left, fg);
                d.line(value, &t, x + lw as i32, tw, bottom as f32, Align::Left, fg);
            }
            artist_base -= label.cap_height() + s.small * 1.2;
        }
        let gap = s.title * 0.6;
        let artist = scene
            .now
            .artist
            .as_ref()
            .map(|a| fit_line(artist_style, a, tw as f32, s.artist_min));
        let space_bottom = match &artist {
            Some(_) => artist_base - artist_style.cap_height() - gap,
            None => artist_base,
        } as i32;
        // The cover is in the middle of the room that it has.
        let side = (space_bottom - top).min(tw).max(0);
        let y = top + (space_bottom - top - side) / 2;
        let slot = Rect::new((w - side) / 2, y, side as u32, side as u32);
        let cover = cover_in(scene, slot, true);
        d.cover(scene, cover, empty);
        if let Some((st, t)) = artist {
            d.line(st, &t, m, tw, artist_base, Align::Centre, second);
        }
        return;
    }

    // The cover at the left. The artist is at the top of the column beside
    // it, and the rows are at the bottom.
    let side = (bottom - top).min(w / 2).max(0) as u32;
    let slot = Rect::new(m, top, side, side);
    let cover = cover_in(scene, slot, false);
    d.cover(scene, cover, empty);
    let x = slot.right() + m;
    let cw = w - x - m;
    // The artist: one line, smaller for a long name, then two lines.
    let two = |px: f32| px * 0.72 + px * 1.1;
    let rows_gap = s.small * 0.9;
    let mut limit = top as f32;
    if let Some(a) = &scene.now.artist {
        let one = fit(artist_style, a, cw as f32, 1, s.artist);
        let artist = if cut(&one) {
            fit(artist_style.with_px(s.artist), a, cw as f32, 2, s.artist)
        } else {
            one
        };
        limit = d.lines(&artist, x, cw, top as f32, 1.1, Align::Left, second) + rows_gap;
    }
    // The form of the rows comes from the smallest room that this panel
    // can give them: the lowest title and an artist of two lines.
    let room = (bottom - top_low).min(w / 2) as f32 - two(s.artist) - rows_gap;
    let form = RowForm::for_room(&s, room);
    let mut list: Vec<(&str, &str)> = Vec::new();
    if let Some(a) = scene.now.album.as_deref().filter(|a| !a.trim().is_empty()) {
        list.push(("FROM", a));
    }
    if let Some(n) = &scene.next {
        list.push(("NEXT", &n.title));
    }
    let base = slot.bottom() as f32;
    rows(d, &list, &s, form, x, cw, base, limit, fg, fg);
}

// -------------------------------------------------------------- Centre Label

/// A record with grooves, a light and a label of one ink.
fn record(d: &mut Draw, cx: f32, cy: f32, r: f32, label: Colour, hole: Colour) {
    let lr = r * 0.41;
    let (g0, g1) = (r * 0.5, r * 0.93);
    let pitch = (r / 30.0).clamp(3.0, 6.0);
    for y in (cy - r) as i32 - 1..=(cy + r) as i32 + 1 {
        for x in (cx - r) as i32 - 1..=(cx + r) as i32 + 1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let rr = (dx * dx + dy * dy).sqrt();
            if rr > r {
                continue;
            }
            // Degrees from the right, counter-clockwise.
            let a = (-dy).atan2(dx).to_degrees().rem_euclid(360.0);
            let lit = (rr > lr + pitch * 2.0 && rr < r * 0.955)
                && ((36.5..52.0).contains(&a) || (221.0..229.0).contains(&a));
            // The gaps between the tracks have no groove.
            let gap = [0.66, 0.81]
                .iter()
                .any(|g: &f32| (rr - r * g).abs() < pitch * 1.3);
            let turn = (rr - g0).rem_euclid(pitch) < 1.0;
            // In the light, only each third groove shows.
            let third = (rr - g0).rem_euclid(pitch * 3.0) < 1.0;
            let groove = rr >= g0 && rr <= g1 && !gap && if lit { third } else { turn };
            let c = if lit != groove {
                Colour::White
            } else {
                Colour::Black
            };
            d.canvas.set(x, y, c);
        }
    }
    d.canvas
        .ring(cx, cy, r - (r / 70.0).max(2.0), r, Colour::Black);
    d.canvas.disc(cx, cy, lr, label);
    d.canvas.disc(cx, cy, (r * 0.05).max(3.0), Colour::Black);
    d.canvas.disc(cx, cy, (r * 0.03).max(2.0), hole);
}

/// The width of a label with the smallest letter space.
pub(crate) fn tag_width(text: &str, px: f32) -> i32 {
    let style = Style::new(Font::Bold, px);
    let pad = (px * 0.6).round() as i32;
    text::width(style, text).ceil() as i32 + 2 * pad
}

/// A small label: capitals on a field of `fill`, with a black outline. The
/// label is at the left or at the right of the width `w` from `x`. Returns
/// its box.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tag(
    d: &mut Draw,
    text: &str,
    px: f32,
    x: i32,
    w: i32,
    y: i32,
    right: bool,
    fill: Colour,
) -> Rect {
    let pad = (px * 0.6).round() as i32;
    let room = (w - 2 * pad) as f32;
    let style = [0.14, 0.06, 0.02]
        .map(|t| Style::new(Font::Bold, px).tracked(t))
        .into_iter()
        .find(|st| text::width(*st, text) <= room)
        .unwrap_or(Style::new(Font::Bold, px));
    let text = text::ellipsize(style, text, room);
    // The letter space after the last letter is not a part of the width.
    let tw = (text::width(style, &text) - px * style.tracking).ceil() as i32;
    let (bw, bh) = (tw + 2 * pad, (px * 1.9).round() as i32);
    let left = if right { x + w - bw } else { x };
    let r = Rect::new(left, y, bw as u32, bh as u32);
    d.canvas.fill(r, fill);
    d.canvas
        .outline(r, (px / 9.0).round().max(2.0) as u32, Colour::Black);
    let base = y as f32 + (bh as f32 + style.cap_height()) / 2.0;
    d.line(
        style,
        &text,
        left + pad,
        tw + pad,
        base,
        Align::Left,
        text_on(fill),
    );
    r
}

/// A record half out of its sleeve, on one ink of the cover. The cover is
/// on the sleeve. The title is very large at the right, below the record,
/// with a rule and the artist under it. The state and the service are on
/// two labels.
pub(crate) fn centre_label(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let s = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = s.margin;
    let ground = cover_ink(scene, Colour::Yellow);
    let fg = text_on(ground);
    let label_ink = scene
        .art
        .as_ref()
        .map(ink::inks)
        .unwrap_or_default()
        .into_iter()
        .find(|i| i.share >= ink::MIN_SHARE && i.ink != ground)
        .map(|i| i.ink)
        .unwrap_or(if ground == Colour::Red {
            Colour::Blue
        } else {
            Colour::Red
        });
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let tw = w - 2 * m;

    // From the bottom: the artist, the rule, then the title above the rule.
    let artist_style = display(s.title * 1.15).tracked(0.02);
    let rule_t = (w.min(h) / 110).max(3);
    let artist_base = (h - m) as f32;
    let rule_y = (artist_base - artist_style.cap_height() - s.small * 0.6).round() as i32 - rule_t;
    let title_base = rule_y as f32 - s.small * 0.65;
    let gap = (s.title * 0.5).round() as i32;
    // The title has room for two lines of this height or more.
    let title_min_h = s.title * 2.6;

    let state = if scene.paused {
        "PAUSED"
    } else {
        "NOW PLAYING"
    };
    let pick = |want: Colour| if ground == want { Colour::White } else { want };
    // PAUSED is on a solid label. NOW PLAYING has only the outline, so the
    // two states are different also from a distance.
    let state_fill = if scene.paused {
        pick(Colour::Red)
    } else {
        ground
    };
    let service = caps(&scene.service);
    let tag_h = (s.small * 1.9).round() as i32;

    // The sleeve. In portrait, the two labels are in a row above it.
    let top = if d.portrait { m + tag_h + m / 2 } else { m };
    let by_height = (title_base - title_min_h) as i32 - gap - top;
    let side = if d.portrait {
        // The record shows 49 % of the side at the right of the sleeve.
        ((tw as f32 / 1.49) as i32).min(by_height)
    } else {
        ((h as f32 * 0.58) as i32).min(by_height)
    }
    .max(0);
    let mut sleeve = Rect::new(m, top, side as u32, side as u32);

    // The title is above the rule, at the right.
    let slot_top = (sleeve.bottom() + gap) as f32;
    let lines = if d.portrait { 4 } else { 2 };
    let title = poster_title(
        &caps(&scene.now.title),
        tw as f32,
        title_base - slot_top,
        lines,
        s.title,
    );
    let title_top = d.lines_up(&title, m, tw, title_base, 0.9, Align::Right, fg);
    // A tall portrait panel has room between the sleeve and the title: the
    // next track goes there, below the record. If no next track shows, the
    // sleeve and the record go to the middle of their room.
    let below = scene.next.as_ref().filter(|_| d.portrait).and_then(|n| {
        let room = title_top - slot_top - gap as f32 * 2.0;
        NextBlock::fit(&s, &n.title, (tw - tw / 3) as f32, room)
    });
    if d.portrait && below.is_none() {
        sleeve.y += (title_top as i32 - gap - sleeve.bottom()).max(0) / 2;
    }
    let r = side as f32 * 0.466;
    let (cx, cy) = (
        sleeve.right() as f32 + side as f32 * 0.023,
        sleeve.y as f32 + side as f32 / 2.0,
    );
    record(d, cx, cy, r, label_ink, ground);
    // The sleeve: a black line, a line of the ground, then the cover.
    let line = (side / 90).max(2);
    d.canvas.fill(sleeve, Colour::Black);
    d.canvas.fill(sleeve.grow(-line), ground);
    let cover = cover_in(scene, sleeve.grow(-2 * line), true);
    d.cover(scene, cover, Colour::Black);

    if d.portrait {
        // The state has the width that it needs, and the service has the
        // remaining width. On a narrow panel, the two labels do not always
        // fit. Then "NOW PLAYING" goes away, as in Standard: only a
        // paused item shows its state.
        let both = tag_width(state, s.small) + m / 2 + tag_width(&service, s.small);
        let x = if scene.paused || both <= tw {
            let room = (tw - m / 2 - tag_width(&service, s.small)).max(tw / 3);
            let t = tag(d, state, s.small, m, room, m, false, state_fill);
            t.right() + m / 2
        } else {
            m
        };
        tag(
            d,
            &service,
            s.small,
            x,
            w - m - x,
            m,
            true,
            pick(Colour::Green),
        );
    } else {
        // The column at the right of the record: the two labels at the
        // top, and the next track at the bottom. A label can be as wide
        // as the record lets it be at its height. The service is first,
        // because the record is narrow at the top.
        let gap = m * 2 / 3;
        let left_at = |y: i32| {
            let dy = (cy - y as f32).max(0.0);
            let dx = (r * r - dy * dy).max(0.0).sqrt();
            ((cx + dx) as i32).max(sleeve.right()) + gap
        };
        let x = left_at(m + tag_h);
        let t = tag(
            d,
            &service,
            s.small,
            x,
            w - m - x,
            m,
            true,
            pick(Colour::Green),
        );
        let y = t.bottom() + (s.small * 0.45) as i32;
        let x = left_at(y + tag_h);
        let t = tag(d, state, s.small, x, w - m - x, y, true, state_fill);
        let x = (cx + r) as i32 + gap;
        let cw = w - m - x;
        // The next track is at the bottom of the column, on the bottom
        // edge of the sleeve.
        let room = sleeve.bottom() as f32 - t.bottom() as f32 - s.small * 0.8;
        let next = scene
            .next
            .as_ref()
            .and_then(|n| NextBlock::fit(&s, &n.title, cw as f32, room));
        if let Some(b) = next {
            b.draw(d, x, cw, sleeve.bottom() as f32 - b.height(), fg);
        }
    }

    if let Some(b) = below {
        b.draw(d, m + tw / 3, tw - tw / 3, slot_top + gap as f32 * 0.5, fg);
    }
    // The rule and the artist, at the right below the title.
    d.canvas
        .fill(Rect::new(m, rule_y, tw as u32, rule_t as u32), fg);
    if let Some(a) = &scene.now.artist {
        let (st, t) = fit_line(artist_style, &caps(a), tw as f32, s.artist);
        d.line(st, &t, m, tw, artist_base, Align::Right, fg);
    }
}

// ---------------------------------------------------------------- Riso Print

/// The two inks of the small Riso Print: the main ink for text and the
/// second ink for the frame, then the ink of the second title line.
///
/// A yellow frame is weak on white paper, and yellow text is not legible
/// there. Thus yellow is the second ink only if the cover has yellow. The
/// second title line is then black.
fn small_riso_inks(scene: &Scene) -> (Colour, Colour, Colour) {
    let (main, mut second) = riso_inks(scene);
    let yellow_cover = scene.art.as_ref().is_some_and(|a| {
        ink::inks(a)
            .iter()
            .any(|i| i.ink == Colour::Yellow && i.share >= 0.01)
    });
    if second == Colour::Yellow && !yellow_cover {
        second = if main == Colour::Blue {
            Colour::Red
        } else {
            Colour::Blue
        };
    }
    let line = match second {
        Colour::Yellow if main == Colour::Black => Colour::Red,
        Colour::Yellow => Colour::Black,
        other => other,
    };
    (main, second, line)
}

/// A two-colour riso print on white paper. A frame of the second ink is out
/// of register on the cover. The title is in two inks, one ink to a line.
pub(crate) fn riso_print(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let s = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = s.margin;
    let (main, second, line_ink) = small_riso_inks(scene);
    d.canvas
        .fill(Rect::new(0, 0, w as u32, h as u32), Colour::White);
    // The frame is this distance up and to the left of the cover.
    let off = (w.min(h) / 50).max(6);
    let frame = if second == Colour::Yellow {
        off * 2 / 3
    } else {
        off / 2
    }
    .max(3) as u32;
    let title = caps(&scene.now.title);
    let small = Style::new(Font::Text, s.small);
    let label = RowForm::label(&s);
    let artist_style = Style::new(Font::Bold, s.title);
    let after_title = s.title * 0.5;
    let album = scene.now.album.as_deref().filter(|a| !a.trim().is_empty());
    let album_gap = s.small * 0.7;
    // The next track on one line: the label in the main ink, then the title.
    let next_row = |d: &mut Draw, x: i32, cw: i32, base: f32| {
        if let Some(n) = &scene.next {
            let lw = (text::width(label, "NEXT") + s.small * 0.7) as i32;
            d.line(label, "NEXT", x, lw, base, Align::Left, main);
            let t = text::ellipsize(small, &n.title, (cw - lw) as f32);
            d.line(small, &t, x + lw, cw - lw, base, Align::Left, Colour::Black);
        }
    };

    if d.portrait {
        let tw = w - 2 * m;
        // The service and the state at the top.
        let head_base = m as f32 + small.cap_height();
        state_line(
            d,
            scene,
            s.small,
            m,
            tw,
            head_base,
            Align::Left,
            false,
            Colour::Black,
        );
        let top = (head_base + s.small * 0.9).round() as i32;
        let gap = (s.title * 0.6).round() as i32;
        // The cover has this side if the text below it leaves the room.
        let full = tw - off;
        // The title has room for two lines of this height or more.
        let side_for = |title_bottom: f32| (title_bottom - s.title * 3.2) as i32 - gap - top - off;
        // A long artist, or a long episode title, gets a second line
        // before it loses letters.
        let artist = scene.now.artist.as_ref().map(|a| {
            let one = fit(artist_style, a, tw as f32, 1, s.artist_min);
            if cut(&one) {
                let small = artist_style.with_px(s.artist_min);
                let two = fit(small, a, tw as f32, 2, s.artist_min);
                crate::small::balance(two, a, tw as f32)
            } else {
                one
            }
        });
        let artist_h = artist
            .as_ref()
            .map_or(artist_style.cap_height(), |f| block_height(f, 1.15))
            + after_title;
        // From the bottom: the next track, the album and the artist. A
        // tall panel has room for the first two with a cover of the full
        // width. The panel size gives this, not the text.
        let foot = (h - m) as f32;
        let next_base = foot;
        let album_base = next_base - label.cap_height() - s.small * 1.1;
        let low_artist = album_base - small.cap_height() - album_gap;
        let extras = side_for(low_artist - artist_h) >= full;
        let artist_base = if extras { low_artist } else { foot };
        let title_bottom = match &artist {
            Some(_) => artist_base - artist_h,
            None => artist_base,
        };
        let side = full.min(side_for(title_bottom)).max(0) as u32;
        let slot = Rect::new(m + off, top + off, side, side);
        let cover = cover_in(scene, slot, false);
        d.cover(scene, cover, Colour::Black);
        d.canvas.outline(cover.offset(-off, -off), frame, second);
        let slot_top = (slot.bottom() + gap) as f32;
        // The title and the artist are one block at the bottom.
        let lines = if extras { 4 } else { 3 };
        // Four lines can leave one word on the last line, so a tall panel
        // takes the smallest number of lines that keeps the size.
        let fit_title = if extras { poster_title } else { headline };
        let tf = fit_title(&title, tw as f32, title_bottom - slot_top, lines, s.title);
        let title_top = title_bottom - block_height(&tf, 0.9);
        two_ink_lines(d, &tf, m, tw, title_top, main, line_ink);
        if let Some(f) = &artist {
            let top = artist_base - block_height(f, 1.15);
            d.lines(f, m, tw, top, 1.15, Align::Left, Colour::Black);
        }
        if extras {
            if let Some(a) = album {
                let t = whole_parts(small, a, tw as f32);
                d.line(small, &t, m, tw, album_base, Align::Left, Colour::Black);
            }
            next_row(d, m, tw, next_base);
        }
        return;
    }

    // The cover at the left, in the middle of the height.
    let (slot, x, cw) = riso_landscape(w, h, &s);
    let cover = cover_in(scene, slot, false);
    // A poster is narrower than the slot. The text starts beside the
    // poster, so no empty band is between them.
    let (x, cw) = if cover.right() < slot.right() {
        let x = cover.right() + off + m;
        (x, w - x - m)
    } else {
        (x, cw)
    };
    d.cover(scene, cover, Colour::Black);
    d.canvas.outline(cover.offset(-off, -off), frame, second);
    // The text keeps the top of the frame and the bottom of the cover.
    let (top, bottom) = ((slot.y - off) as f32, slot.bottom() as f32);

    // The service and the state at the top of the column.
    let head_rows = state_rows(scene, s.small, cw, true);
    let head_base = top + small.cap_height() + (head_rows - 1) as f32 * s.small * 1.5;
    state_line(
        d,
        scene,
        s.small,
        x,
        cw,
        head_base,
        Align::Left,
        true,
        Colour::Black,
    );

    // The title, then the artist and the album below it. The next track
    // is at the bottom of the column.
    let slot_top = head_base + s.small * 0.9;
    let col = RisoColumn::fit(&s, scene, cw as f32, bottom - slot_top);
    if col.next {
        next_row(d, x, cw, bottom);
    }
    two_ink_lines(d, &col.title, x, cw, slot_top, main, line_ink);
    let mut y = slot_top + block_height(&col.title, 0.9);
    if let Some(f) = &col.artist {
        y = d.lines(f, x, cw, y + after_title, 1.1, Align::Left, Colour::Black);
    }
    if let Some(a) = album.filter(|_| col.album) {
        let t = whole_parts(small, a, cw as f32);
        y += album_gap + small.cap_height();
        d.line(small, &t, x, cw, y, Align::Left, Colour::Black);
    }
}

/// Riso Print in landscape: the slot of the cover, then the left edge and
/// the width of the text column.
fn riso_landscape(w: i32, h: i32, s: &Sizes) -> (Rect, i32, i32) {
    let m = s.margin;
    let off = (w.min(h) / 50).max(6);
    let side = (h - 2 * m - off).min(w * 48 / 100).max(0);
    let slot = Rect::new(m + off, (h - side + off) / 2, side as u32, side as u32);
    let x = slot.right() + m;
    (slot, x, w - x - m)
}

/// A row of facts with " · " between them, for a width of `w`. A film or
/// a TV episode has its facts in this row ("Series 2 · Episode 5 · 2023 ·
/// 52 min"). A fact that has no room goes away, from the last fact: a
/// part of a fact has no use. A row with one part loses its end.
fn whole_parts(style: Style, row: &str, w: f32) -> String {
    let mut parts: Vec<&str> = row.split(" · ").collect();
    while parts.len() > 1 && text::width(style, &parts.join(" · ")) > w {
        parts.pop();
    }
    text::ellipsize(style, &parts.join(" · "), w)
}

/// The text column of Riso Print in landscape, below the state line.
struct RisoColumn {
    title: Fitted,
    artist: Option<Fitted>,
    /// False: the album and the next track went away for a long title.
    album: bool,
    next: bool,
}

impl RisoColumn {
    /// A long title gets more room in steps, and "…" is the last step.
    /// The steps: all items. Then no album. Then a smaller artist and a
    /// fifth title line. Then a smaller title. Then no next track.
    fn fit(s: &Sizes, scene: &Scene, width: f32, height: f32) -> Self {
        let title = caps(&scene.now.title);
        let small = Style::new(Font::Text, s.small);
        let has_album = scene
            .now
            .album
            .as_deref()
            .is_some_and(|a| !a.trim().is_empty());
        let next_h = RowForm::label(s).cap_height() + s.small * 1.1;
        let album_h = s.small * 0.7 + small.cap_height();
        // (album, artist size, title lines, smallest title, next track)
        let steps = [
            (true, s.title, 4, s.title, true),
            (false, s.title, 4, s.title, true),
            (false, s.artist, 5, s.title, true),
            (false, s.artist, 5, s.title_min, true),
            (false, s.artist, 5, s.title_min, false),
        ];
        let column = |&(album, artist_px, lines, min_px, next): &(bool, f32, usize, f32, bool)| {
            let artist = scene.now.artist.as_ref().map(|a| {
                let style = Style::new(Font::Bold, artist_px);
                fit(style, a, width, 2, s.artist)
            });
            let mut room = height;
            if next && scene.next.is_some() {
                room -= next_h;
            }
            if album && has_album {
                room -= album_h;
            }
            if let Some(f) = &artist {
                room -= s.title * 0.5 + block_height(f, 1.1);
            }
            Self {
                title: poster_title(&title, width, room, lines, min_px),
                artist,
                album,
                next,
            }
        };
        let (last, first) = steps.split_last().expect("the list has steps");
        first
            .iter()
            .map(column)
            .find(|c| !cut(&c.title))
            .unwrap_or_else(|| column(last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Orientation;
    use crate::canvas::Canvas;
    use crate::nowplaying::{ArtTone, Layout, Media, Track, render};
    use gatefold_panel::PanelProfile;
    use image::{Rgb, RgbImage};

    const LONG: &str = "The Night We Drove All the Way to the Coast and Back Again";

    /// The worst case for room: each text is long.
    fn long(art: Option<RgbImage>, paused: bool) -> Scene {
        Scene {
            now: Track {
                title: LONG.into(),
                artist: Some("The Example Band and Their Many Friends".into()),
                album: Some("Songs for an Empty Pier, Volume Two".into()),
            },
            next: Some(Track {
                title: "A Different Song With a Long Title Also".into(),
                artist: None,
                album: None,
            }),
            then: None,
            art,
            service: "Audiobookshelf".into(),
            paused,
            media: Media::Music,
        }
    }

    fn short(art: Option<RgbImage>) -> Scene {
        Scene {
            now: Track {
                title: "Harbour Lights".into(),
                artist: Some("The Quiet Weather".into()),
                album: None,
            },
            next: None,
            then: None,
            art,
            service: "Navidrome".into(),
            paused: false,
            media: Media::Music,
        }
    }

    fn art() -> RgbImage {
        RgbImage::from_fn(300, 300, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 90]))
    }

    fn panels() -> Vec<PanelProfile> {
        PanelProfile::all()
            .into_iter()
            .filter(crate::is_small)
            .collect()
    }

    const MUSIC: [Layout; 3] = [Layout::TourBill, Layout::CentreLabel, Layout::RisoPrint];

    /// Draw the layout in view coordinates.
    fn draw(layout: Layout, scene: &Scene, p: &PanelProfile, o: Orientation) -> Canvas {
        let (w, h) = o.view_size(p);
        let mut d = Draw {
            canvas: Canvas::new(w, h, Colour::White),
            profile: p,
            tone: ArtTone::default(),
            portrait: matches!(o, Orientation::Portrait),
        };
        match layout {
            Layout::TourBill => tour_bill(&mut d, scene),
            Layout::CentreLabel => centre_label(&mut d, scene),
            Layout::RisoPrint => riso_print(&mut d, scene),
            other => panic!("{other:?} is not in this module"),
        }
        d.canvas
    }

    #[test]
    fn each_layout_draws_on_each_small_panel() {
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                for layout in MUSIC {
                    for scene in [
                        long(None, true),
                        long(Some(art()), false),
                        short(None),
                        short(Some(art())),
                    ] {
                        let f = render(&scene, layout, &p, o, ArtTone::default());
                        assert_eq!((f.width(), f.height()), (p.width, p.height), "{}", p.name);
                        assert_eq!(f.first_code_outside(&p.colours()), None, "{}", p.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_small_panel_has_seven_different_layouts() {
        let p = PanelProfile::inky_impression_57();
        let scene = short(Some(art()));
        let frame = |l| render(&scene, l, &p, Orientation::Landscape, ArtTone::default());
        let all = Layout::SMALL.map(frame);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.pixels() != b.pixels());
            }
        }
        // A small panel has each layout of the 13.3" panel.
        assert_eq!(Layout::for_panel(&p), &Layout::ALL);
        for l in Layout::ALL {
            assert_eq!(l.on(&p), l);
        }
    }

    #[test]
    fn a_row_of_facts_loses_whole_facts() {
        let style = Style::new(Font::Text, 18.0);
        let row = "Series 2 · Episode 5 · 2023 · 52 min";
        let all = text::width(style, row);
        assert_eq!(whole_parts(style, row, all + 1.0), row);
        let less = whole_parts(style, row, all - 1.0);
        assert_eq!(less, "Series 2 · Episode 5 · 2023");
        assert_eq!(whole_parts(style, row, 30.0).chars().last(), Some('…'));
        // An album has one part: it loses its end.
        let album = whole_parts(style, "Songs for an Empty Pier", 90.0);
        assert!(album.ends_with('…'));
    }

    /// With the longest texts, nothing is in the margin: each text stops at
    /// its box. The band of Tour Bill goes to the edges, so that layout
    /// has no bottom margin.
    #[test]
    fn long_texts_stay_out_of_the_margin() {
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                for layout in MUSIC {
                    for paused in [false, true] {
                        let c = draw(layout, &long(None, paused), &p, o);
                        let (w, h) = (c.width() as i32, c.height() as i32);
                        let m = Sizes::new(w.min(h) as f32, |mm| mm * p.ppi() / 25.4).margin;
                        let ground = c.get(1, 1);
                        let bottom = if layout == Layout::TourBill {
                            h * 3 / 4
                        } else {
                            h
                        };
                        let clear = |x: i32, y: i32| {
                            assert_eq!(
                                c.get(x, y),
                                ground,
                                "{} {o:?} {layout:?} paused={paused}: ({x}, {y})",
                                p.name
                            );
                        };
                        for y in 0..bottom {
                            for x in (2..m - 2).chain(w - m + 2..w - 2) {
                                clear(x, y);
                            }
                        }
                        // A letter can go below the last baseline (the "y" of
                        // "Many"). Thus the test reads only the outer half
                        // of the bottom margin.
                        for x in 0..w {
                            for y in 2..m - 2 {
                                clear(x, y);
                                if layout != Layout::TourBill && y < m / 2 {
                                    clear(x, h - 1 - y);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tour_bill_has_a_band_at_the_foot() {
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                // With no cover, the ground is black and the band is yellow.
                let c = draw(Layout::TourBill, &short(None), &p, o);
                let (w, h) = (c.width() as i32, c.height() as i32);
                assert_eq!(c.get(1, 1), Some(Colour::Black.code()));
                for x in [0, w / 2, w - 1] {
                    assert_eq!(c.get(x, h - 2), Some(Colour::Yellow.code()), "{}", p.name);
                }
            }
        }
    }

    #[test]
    fn riso_print_is_on_white_paper() {
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                let c = draw(Layout::RisoPrint, &long(Some(art()), true), &p, o);
                let (w, h) = (c.width() as i32, c.height() as i32);
                for (x, y) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] {
                    assert_eq!(c.get(x, y), Some(Colour::White.code()), "{}", p.name);
                }
            }
        }
    }

    #[test]
    fn a_usual_title_keeps_all_its_letters() {
        // The narrowest title box of each panel: the portrait width.
        for p in panels() {
            let short_side = p.width.min(p.height) as f32;
            let long_side = p.width.max(p.height) as f32;
            let s = Sizes::new(short_side, |mm| mm * p.ppi() / 25.4);
            let width = short_side - 2.0 * s.margin as f32;
            for title in ["HARBOUR LIGHTS", &caps(LONG)] {
                let f = poster_title(title, width, long_side * 0.25, 3, s.title);
                assert!(!cut(&f), "{}: {:?}", p.name, f.lines);
                assert!(f.style.px >= s.title, "{}", p.name);
                for line in &f.lines {
                    assert!(text::width(f.style, line) <= width, "{}: {line}", p.name);
                }
            }
        }
    }

    /// Riso Print has the narrowest title column. A long title loses the
    /// album and its size before it loses letters.
    #[test]
    fn riso_print_keeps_a_long_title() {
        let scene = Scene {
            now: Track {
                title: LONG.into(),
                artist: Some("Orla and the Late Ferries".into()),
                album: Some("Songs for an Empty Pier".into()),
            },
            ..long(None, true)
        };
        for p in panels() {
            let (w, h) = (p.width as i32, p.height as i32);
            let s = Sizes::new(h as f32, |mm| mm * p.ppi() / 25.4);
            let (slot, _, cw) = riso_landscape(w, h, &s);
            // A paused player with a long service name: two state rows.
            let head = Style::new(Font::Text, s.small).cap_height() + s.small * 1.5;
            let off = (h / 50).max(6);
            let height = (slot.h as i32 + off) as f32 - head - s.small * 0.9;
            let col = RisoColumn::fit(&s, &scene, cw as f32, height);
            assert!(!cut(&col.title), "{}: {:?}", p.name, col.title.lines);
            assert!(col.title.style.px >= s.title_min, "{}", p.name);
            // The artist stays, with all its letters.
            assert!(col.artist.is_some_and(|a| !cut(&a)), "{}", p.name);
            // A short title keeps each item.
            let short = Scene {
                now: Track {
                    title: "Harbour Lights".into(),
                    ..scene.now.clone()
                },
                ..scene.clone()
            };
            let col = RisoColumn::fit(&s, &short, cw as f32, height);
            assert!(col.album && col.next && !cut(&col.title), "{}", p.name);
            assert_eq!(col.title.style.px.max(s.title), col.title.style.px);
        }
    }

    #[test]
    fn the_rows_of_tour_bill_have_one_form_for_each_panel() {
        // More room never gives a smaller form.
        for p in panels() {
            let s = Sizes::new(p.height as f32, |mm| mm * p.ppi() / 25.4);
            let forms: Vec<RowForm> = [0.0, 80.0, 120.0, 160.0, 400.0]
                .map(|room| RowForm::for_room(&s, room))
                .to_vec();
            assert_eq!(forms[0], RowForm::Inline, "{}", p.name);
            assert_eq!(forms[4], RowForm::Large, "{}", p.name);
            assert!(RowForm::Large.height(&s, 2) > RowForm::Stacked.height(&s, 2));
            assert!(RowForm::Stacked.height(&s, 2) > RowForm::Inline.height(&s, 2));
        }
    }

    #[test]
    fn tour_bill_shows_the_last_word_of_a_usual_album() {
        // On the 600 × 400 panel the rows are inline, and the album gets a
        // second line. A cut album would give the same picture for the
        // two albums.
        let p = PanelProfile::by_id("inky-impression-4-spectra6").unwrap();
        let frame = |album: &str| {
            let mut scene = short(Some(art()));
            scene.now.album = Some(album.into());
            scene.next = Some(Track {
                title: "Low Tide".into(),
                artist: None,
                album: None,
            });
            render(
                &scene,
                Layout::TourBill,
                &p,
                Orientation::Landscape,
                ArtTone::default(),
            )
        };
        let (pier, road) = (
            frame("Songs for an Empty Pier"),
            frame("Songs for an Empty Road"),
        );
        assert!(pier.pixels() != road.pixels());
    }

    #[test]
    fn centre_label_has_no_hole_with_no_next_track() {
        // Portrait, from the top: the margin, the labels, a gap, the sleeve,
        // a gap, then the title. With no next track, the two gaps are
        // almost equal.
        for p in panels() {
            let scene = short(Some(art()));
            let c = draw(Layout::CentreLabel, &scene, &p, Orientation::Portrait);
            let (w, h) = Orientation::Portrait.view_size(&p);
            let ground = c.get(2, 2);
            let empty = |y: i32| (0..w as i32).all(|x| c.get(x, y) == ground);
            let mut gaps = Vec::new();
            let mut start = None;
            for y in 0..h as i32 {
                match (empty(y), start) {
                    (true, None) => start = Some(y),
                    (false, Some(s)) => {
                        gaps.push(y - s);
                        start = None;
                    }
                    _ => {}
                }
            }
            let (above, below) = (gaps[1], gaps[2]);
            let margin = (w as f32 * 0.054) as i32;
            assert!(
                (above - below).abs() <= margin,
                "{}: {above} above, {below} below",
                p.name
            );
        }
    }

    #[test]
    fn riso_print_has_a_second_ink_that_shows_on_white() {
        // A blue cover with no second ink: the frame is red, not yellow.
        let blue = RgbImage::from_pixel(64, 64, Rgb([30, 40, 200]));
        let scene = short(Some(blue));
        let (main, second, line) = small_riso_inks(&scene);
        assert_eq!(
            (main, second, line),
            (Colour::Blue, Colour::Red, Colour::Red)
        );
        // A cover with yellow keeps its yellow frame. The second title
        // line is black, because yellow text is not legible on white.
        let green_yellow = RgbImage::from_fn(64, 64, |_, y| {
            if y % 16 < 8 {
                Rgb([20, 150, 50])
            } else {
                Rgb([240, 220, 30])
            }
        });
        let (main, second, line) = small_riso_inks(&short(Some(green_yellow)));
        assert_eq!(second, Colour::Yellow);
        assert_ne!(main, Colour::Yellow);
        assert_eq!(line, Colour::Black);
        // With no cover: red and blue.
        let (main, second, line) = small_riso_inks(&short(None));
        assert_eq!(
            (main, second, line),
            (Colour::Red, Colour::Blue, Colour::Blue)
        );
    }

    #[test]
    fn the_two_labels_of_centre_label_fit_in_portrait() {
        // A paused player and the longest service name.
        for p in panels() {
            let short_side = p.width.min(p.height);
            let s = Sizes::new(short_side as f32, |mm| mm * p.ppi() / 25.4);
            let tw = short_side as i32 - 2 * s.margin;
            let both =
                tag_width("PAUSED", s.small) + s.margin / 2 + tag_width("AUDIOBOOKSHELF", s.small);
            assert!(both <= tw, "{}: {both} > {tw}", p.name);
        }
    }
}

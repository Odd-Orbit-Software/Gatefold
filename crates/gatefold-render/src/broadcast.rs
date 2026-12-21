//! Now-playing scenes for podcast episodes that show radio equipment. The
//! drawings come from the approved mockups in docs/planning/mockups/themes.
//!
//! - **On air**: a light box with the words ON AIR, a broadcast microphone
//!   and the show art in a frame. The light box is lit when the episode
//!   plays and dark during a pause.
//!
//! - **Archive tape**: an open-reel spool and its box. A typed label on
//!   the box has the programme, the title, the number, the date and the
//!   producer. The show art is on the box.

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::spoken::{Spoken, clean, cover_title, date, ink_of, number};
use crate::text::{Font, Style, caps, fit_box, fit_line, shape};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.01)
}

fn state(s: &Spoken) -> &'static str {
    if s.paused { "PAUSED" } else { "NOW LISTENING" }
}

/// Light grey for the metal of the microphone: white with black dots. The
/// panel has no grey ink.
fn metal(x: i32, y: i32) -> Colour {
    let (cx, cy) = (x.rem_euclid(6), y.rem_euclid(6));
    let dot = |ox: i32, oy: i32| (cx - ox).abs() < 2 && (cy - oy).abs() < 2 && cx >= ox && cy >= oy;
    if dot(0, 0) || dot(3, 3) { INK } else { PAPER }
}

/// The light box, seen from the right and from above: `r` is its front and
/// its side shows at the left and at the foot. ON AIR is in red on yellow
/// when `lit`, and dark when not.
fn sign(d: &mut Draw, r: Rect, lit: bool) {
    let depth = r.h as i32 / 8;
    for i in 0..=depth {
        d.canvas.fill(r.offset(-i, i), INK);
    }
    d.canvas.fill(r.grow(-4), Colour::Red);
    let band = (r.h as i32 / 11).max(8);
    let face = r.grow(-4 - band);
    d.canvas.fill(face, INK);
    let glass = face.grow(-4);
    if lit {
        d.canvas.fill(glass, Colour::Yellow);
        d.canvas.outline(glass.grow(-band / 2), 4, Colour::Red);
    } else {
        for y in glass.y..glass.bottom() {
            for x in glass.x..glass.right() {
                d.canvas.set(x, y, shapes::moulding(x, y));
            }
        }
    }
    let inner = glass.grow(-band);
    let (st, text) = fit_line(
        display(inner.h as f32 * 0.9).tracked(0.04),
        "ON AIR",
        inner.w as f32 - 2.0 * band as f32,
        28.0,
    );
    let base = inner.y as f32 + (inner.h as f32 + st.cap_height()) / 2.0;
    let ink = if lit { Colour::Red } else { INK };
    d.line(st, &text, inner.x, inner.w as i32, base, Align::Centre, ink);
}

/// A broadcast microphone on a desk stand. `cx` is its centre line, `top`
/// is the top of the head, and `k` is the size: the microphone is 402 × `k`
/// high. The head hangs in the yoke on two pins and does not touch it.
fn microphone(d: &mut Draw, cx: f32, top: f32, k: f32) {
    let px = |v: f32| (v * k).round() as i32;
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        Rect::new(
            (cx + x * k).round() as i32,
            (top + y * k).round() as i32,
            px(w).max(1) as u32,
            px(h).max(1) as u32,
        )
    };
    let line = px(2.6).max(3);

    // The yoke: two arms and a half circle under the head.
    let yoke = rect(-81.5, 127.0, 163.0, 183.0);
    let rad = yoke.w as f32 / 2.0;
    let band_w = px(5.0).max(4);
    let white = yoke.grow(-line);
    let hole = white.grow(-band_w);
    let open = hole.grow(-line);
    let from = (top + 162.0 * k).round() as i32;
    for y in from - px(6.0)..yoke.bottom() {
        for x in yoke.x..yoke.right() {
            if !shapes::in_round_rect(x, y, yoke, rad)
                || (y < from && (x - yoke.x - yoke.w as i32 / 2).abs() < hole.w as i32 / 2)
            {
                continue;
            }
            let c = if shapes::in_round_rect(x, y, open, rad - (2 * line + band_w) as f32) {
                continue;
            } else if shapes::in_round_rect(x, y, hole, rad - (line + band_w) as f32)
                || !shapes::in_round_rect(x, y, white, rad - line as f32)
                || y < from - px(6.0) + line
            {
                INK
            } else {
                PAPER
            };
            d.canvas.set(x, y, c);
        }
    }

    // The stem and the foot: one shape that gets wider to the desk. The
    // right side is in shade.
    let (y0, y1, y2, y3) = (296.0, 358.0, 396.0, 402.0);
    for y in (top + y0 * k) as i32..(top + y3 * k) as i32 {
        let v = (y as f32 - top) / k;
        let half = |v: f32| {
            if v < y1 {
                14.0 + 6.0 * (v - y0) / (y1 - y0)
            } else {
                20.0 + 75.0 * ((v - y1) / (y2 - y1)).min(1.0).powf(2.2)
            }
        };
        let hw = half(v) * k;
        for x in (cx - hw) as i32..=(cx + hw) as i32 {
            let u = x as f32 - cx;
            let edge = (hw - u.abs()).min((top + y3 * k) - y as f32);
            // The top line of the foot, where the stem goes wider.
            let over = half(v - line as f32 / k) * k;
            let shade = (6.0 + (v - y1).max(0.0) * 0.45) * k;
            let c = if edge < line as f32 || u.abs() > over || u > shade {
                INK
            } else {
                metal(x, y)
            };
            d.canvas.set(x, y, c);
        }
    }

    // The head: metal, with the right side in shade.
    let head = rect(-57.0, 0.0, 114.0, 285.0);
    let hr = head.w as f32 / 2.0;
    shapes::round_rect(&mut d.canvas, head, hr, INK);
    let body = head.grow(-line);
    let light = body.offset(-px(19.0), 0);
    for y in body.y..body.bottom() {
        for x in body.x..body.right() {
            if shapes::in_round_rect(x, y, body, hr - line as f32)
                && shapes::in_round_rect(x, y, light, hr - line as f32)
            {
                d.canvas.set(x, y, metal(x, y));
            }
        }
    }

    // The pins from the band to the yoke, with a red knob at each end.
    for side in [-1.0f32, 1.0] {
        let pin = rect(if side < 0.0 { -80.0 } else { 62.0 }, 173.0, 18.0, 9.0);
        d.canvas.fill(pin, INK);
        d.canvas.fill(
            Rect::new(pin.x, pin.y + line, pin.w, pin.h - 2 * line as u32),
            PAPER,
        );
        let knob = rect(if side < 0.0 { -95.0 } else { 82.0 }, 166.0, 13.0, 23.0);
        shapes::round_rect(&mut d.canvas, knob, 6.0 * k, INK);
        shapes::round_rect(&mut d.canvas, knob.grow(-line), 4.0 * k, Colour::Red);
    }
    // The band around the head: a wide ring over a narrow ring, and a
    // black switch at the right.
    let lip = rect(-58.0, 190.0, 116.0, 17.0);
    d.canvas.fill(lip, INK);
    d.canvas.fill(lip.grow(-line), Colour::Red);
    let band = rect(-65.0, 162.0, 130.0, 35.0);
    d.canvas.fill(band, INK);
    d.canvas.fill(band.grow(-line), Colour::Red);
    d.canvas.fill(rect(32.0, 167.0, 26.0, 25.0), INK);
}

/// The show art in a picture frame. `r` is the outside of the frame.
fn framed(d: &mut Draw, s: &Spoken, r: Rect) {
    d.canvas.fill(r, INK);
    d.canvas.fill(r.grow(-4), PAPER);
    let art = r.grow(-(r.w as i32) / 18);
    d.art_or_title(s.art.as_ref(), art, INK, &cover_title(s));
    d.canvas.outline(art, 3, INK);
}

/// A small label: capitals on a field of `fill`. Returns its box.
pub(crate) fn tag(
    d: &mut Draw,
    text: &str,
    x: i32,
    y: i32,
    a: Align,
    fill: Option<Colour>,
    fg: Colour,
) -> Rect {
    let st = Style::new(Font::Bold, 30.0).tracked(0.18);
    let tw = shape(st, text).width - st.px * st.tracking;
    let (w, h) = (tw as i32 + 44, 56);
    let left = if a == Align::Right { x - w } else { x };
    let r = Rect::new(left, y, w as u32, h as u32);
    match fill {
        Some(c) => d.canvas.fill(r, c),
        None => d.canvas.outline(r, 4, fg),
    }
    shape(st, text).draw(
        &mut d.canvas,
        (left + 22) as f32,
        y as f32 + (h as f32 + st.cap_height()) / 2.0,
        fg,
    );
    r
}

/// "EPISODE 48 · 12 DECEMBER 2026", from the data that the service gives.
/// With no number and no date, the publisher.
fn episode_line(s: &Spoken) -> Option<String> {
    let parts: Vec<String> = [
        number(&s.episode).map(|n| format!("EPISODE {n}")),
        date(s).map(|(day, month, year)| format!("{day} {} {year}", caps(month))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        clean(&s.publisher).map(|p| caps(&p))
    } else {
        Some(parts.join(" · "))
    }
}

/// A radio studio: the scene of the approved mockup.
pub(crate) fn on_air(d: &mut Draw, s: &Spoken) {
    let ground = match ink_of(s, Colour::Blue) {
        // The light box is red: it does not show well on a red wall.
        c if c == PAPER || c == INK || c == Colour::Red => Colour::Blue,
        c => c,
    };
    let fg = text_on(ground);
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let show = clean(&s.by).map(|v| caps(&v));
    let title = caps(&s.title);
    // The left, the width and the top of the text, the largest title, the
    // room for the title, and the top of the labels at the foot.
    let (x, cw, top, title_px, title_h, tags_y);
    // The room for the name of the show: in landscape, the state is at its
    // right.
    let room;
    if d.portrait {
        (x, cw, top, title_px, title_h, tags_y) = (60, w - 120, 770.0, 290.0, 460.0, 1490);
        framed(d, s, Rect::new(60, 60, 640, 640));
        sign(d, Rect::new(770, 60, 370, 185), !s.paused);
        microphone(d, 944.0, 304.0, 396.0 / 402.0);
        let red = Some(Colour::Red);
        tag(d, state(s), w - 60, tags_y, Align::Right, red, PAPER);
        room = cw;
    } else {
        (x, cw, top, title_px, title_h, tags_y) = (117, 1367, 655.0, 238.0, 210.0, 1110);
        sign(d, Rect::new(125, 85, 423, 211), !s.paused);
        microphone(d, 736.0, 83.0, 4.0 / 3.0);
        framed(d, s, Rect::new(945, 84, 539, 539));
        let red = Some(Colour::Red);
        room = tag(d, state(s), x + cw, 683, Align::Right, red, PAPER).x - 40 - x;
    }
    // The row of the show is there with or without a name: the title
    // stays under the state.
    let row = display(116.0).cap_height();
    if let Some(show) = show {
        let (st, t) = fit_line(display(116.0), &show, room as f32, 44.0);
        d.line(st, &t, x, cw, top + row, Align::Left, fg);
    }
    let lines = if d.portrait { 3 } else { 2 };
    let f = fit_box(
        display(title_px),
        &title,
        cw as f32,
        title_h,
        lines,
        0.9,
        60.0,
    );
    let base = d.lines(&f, x, cw, top + row + 36.0, 0.9, Align::Left, fg);
    if let Some(line) = episode_line(s) {
        // The line gets smaller when a long title leaves less room.
        let (mut st, mut t) = fit_line(display(148.0), &line, cw as f32, 44.0);
        let room = tags_y as f32 - 34.0 - base - 36.0;
        if st.cap_height() > room {
            let px = (st.px * room / st.cap_height()).max(44.0);
            (st, t) = fit_line(display(px), &line, cw as f32, 44.0);
        }
        d.line(
            st,
            &t,
            x,
            cw,
            base + 36.0 + st.cap_height(),
            Align::Left,
            fg,
        );
    }
    tag(d, &caps(&s.service), x, tags_y, Align::Left, None, fg);
}

/// An open-reel spool of tape with three windows. `c` is its centre and
/// `rad` is its radius.
fn reel(d: &mut Draw, c: (f32, f32), rad: f32) {
    let line = (rad / 100.0).round().max(3.0);
    // The rim, then the flange.
    for (r, ink) in [
        (rad, Colour::Red),
        (rad - 2.5 * line, PAPER),
        (rad - 5.0 * line, INK),
        (rad - 6.0 * line, PAPER),
    ] {
        d.canvas.disc(c.0, c.1, r, ink);
    }
    // The windows: the tape shows in them, with a line at each few turns.
    let (r1, r2, half) = (rad * 0.42, rad * 0.85, 43f32.to_radians());
    let reach = rad.ceil() as i32;
    for y in -reach..=reach {
        for x in -reach..=reach {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let r = fx.hypot(fy);
            if r < r1 || r > r2 {
                continue;
            }
            let a = fy.atan2(fx);
            let off = [180f32, 60.0, -60.0]
                .iter()
                .map(|w| {
                    let t = (a - w.to_radians()).rem_euclid(std::f32::consts::TAU);
                    t.min(std::f32::consts::TAU - t)
                })
                .fold(f32::MAX, f32::min);
            if off > half {
                continue;
            }
            let (px, py) = (c.0 as i32 + x, c.1 as i32 + y);
            let edge = (r - r1).min(r2 - r).min((half - off) * r);
            let turn = (r - r1) as i32 % (6.0 * line) as i32;
            let ink = if edge < line || turn < line as i32 - 1 || (px + py) % 2 == 0 {
                INK
            } else {
                PAPER
            };
            d.canvas.set(px, py, ink);
        }
    }
    // The hub, with three holes around the hole for the spindle.
    d.canvas.disc(c.0, c.1, rad * 0.35, INK);
    d.canvas.disc(c.0, c.1, rad * 0.35 - 2.5 * line, PAPER);
    d.canvas.disc(c.0, c.1, rad * 0.075, INK);
    for deg in [-90f32, 30.0, 150.0] {
        let (sin, cos) = deg.to_radians().sin_cos();
        let hole = (c.0 + cos * rad * 0.185, c.1 + sin * rad * 0.185);
        d.canvas.disc(hole.0, hole.1, rad * 0.075, INK);
    }
}

/// One row of the typed label: a word in `ink`, then the value.
fn typed(d: &mut Draw, word: &str, value: Option<String>, x: i32, w: i32, base: f32, ink: Colour) {
    let st = Style::new(Font::Bold, 30.0);
    let run = shape(st, word);
    run.draw(&mut d.canvas, x as f32, base, ink);
    let left = x + run.width as i32 + 12;
    if let Some(v) = value {
        let (vs, v) = fit_line(st, &v, (x + w - left) as f32, 28.0);
        shape(vs, &v).draw(&mut d.canvas, left as f32, base, INK);
    }
}

/// The box of the tape from the front, with the show art and the typed
/// label. `r` is the front of the box.
fn tape_box(d: &mut Draw, s: &Spoken, r: Rect, card: Colour) {
    // The right side and the bottom side, then the front.
    let depth = (r.w as i32 / 48).max(8);
    for i in 0..=depth {
        d.canvas.fill(r.offset(i, i), INK);
    }
    let (l, t, rt, b, dp) = (
        r.x as f32,
        r.y as f32,
        r.right() as f32,
        r.bottom() as f32,
        depth as f32,
    );
    shapes::polygon(
        &mut d.canvas,
        &[
            (rt + 2.0, t + 7.0),
            (rt + dp - 3.0, t + dp + 2.0),
            (rt + dp - 3.0, b + dp - 6.0),
            (rt + 2.0, b - 1.0),
        ],
        |_, _| card,
    );
    shapes::polygon(
        &mut d.canvas,
        &[
            (l + 7.0, b + 2.0),
            (rt - 1.0, b + 2.0),
            (rt + dp - 6.0, b + dp - 3.0),
            (l + dp + 2.0, b + dp - 3.0),
        ],
        |_, _| card,
    );
    d.canvas.fill(r.grow(-4), card);

    // The thumb cut at the top.
    let cx = l + r.w as f32 / 2.0;
    let (nw, nh) = (r.w as f32 * 0.15, r.h as f32 * 0.062);
    let cut = [
        (cx - nw, t + 4.0),
        (cx + nw, t + 4.0),
        (cx + nw * 0.86, t + nh),
        (cx - nw * 0.86, t + nh),
    ];
    shapes::polygon(&mut d.canvas, &cut, |_, _| INK);
    let inner = [
        (cut[0].0 + 6.0, cut[0].1),
        (cut[1].0 - 6.0, cut[1].1),
        (cut[2].0 - 5.0, cut[2].1 - 4.0),
        (cut[3].0 + 5.0, cut[3].1 - 4.0),
    ];
    shapes::polygon(&mut d.canvas, &inner, shapes::moulding);

    // The label at the foot: four ruled rows.
    let m = r.w as i32 * 7 / 100;
    let row = 50;
    let label = Rect::new(
        r.x + m,
        r.bottom() - m - 4 * row - 14,
        r.w - 2 * m as u32,
        (4 * row + 14) as u32,
    );
    d.canvas.fill(label, INK);
    d.canvas.fill(label.grow(-3), PAPER);
    let (x, w) = (label.x + 18, label.w as i32 - 36);
    let day = date(s).map(|(day, month, year)| format!("{day} {} {year}", caps(month)));
    let rows = [
        ("PROGRAMME:", clean(&s.by).map(|v| caps(&v)), Colour::Blue),
        (
            "TITLE:",
            Some(caps(&s.title)).filter(|v| !v.is_empty()),
            Colour::Blue,
        ),
        ("DATE:", day, Colour::Blue),
        (
            "PRODUCER:",
            clean(&s.publisher).map(|v| caps(&v)),
            Colour::Red,
        ),
    ];
    for (i, (word, value, ink)) in rows.into_iter().enumerate() {
        let base = (label.y + 3 + row * (i as i32 + 1)) as f32 - 9.0;
        let mut room = w;
        if i == 0
            && let Some(n) = number(&s.episode)
        {
            // The number is at the right of the first row.
            let st = Style::new(Font::Bold, 30.0);
            let nw = (shape(st, "No:").width + shape(st, &n).width) as i32 + 12;
            typed(d, "No:", Some(n), x + w - nw, nw, base, Colour::Red);
            d.canvas.fill(
                Rect::new(x + w - nw, base as i32 + 8, nw as u32, 3),
                Colour::Red,
            );
            room = w - nw - 24;
        }
        typed(d, word, value, x, room, base, ink);
        d.canvas
            .fill(Rect::new(x, base as i32 + 8, room as u32, 3), ink);
    }

    // The show art, square, between the cut and the label.
    let top = r.y + nh as i32 + 14;
    let side = (label.y - 16 - top).min(r.w as i32 - 2 * m).max(1);
    let art = Rect::new(
        r.x + (r.w as i32 - side) / 2,
        top + (label.y - 16 - top - side) / 2,
        side as u32,
        side as u32,
    );
    d.art_or_title(s.art.as_ref(), art, INK, &cover_title(s));
    d.canvas.outline(art, 3, INK);
}

/// A spool of tape and its box: the scene of the approved mockup.
pub(crate) fn archive_tape(d: &mut Draw, s: &Spoken) {
    let ground = match ink_of(s, Colour::Blue) {
        c if c == PAPER || c == INK => Colour::Blue,
        c => c,
    };
    let card = if ground == Colour::Yellow {
        PAPER
    } else {
        Colour::Yellow
    };
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    // The title in a white band, then the scene in a frame.
    let band = if d.portrait { 300 } else { 233 };
    let f = fit_box(
        display(252.0),
        &caps(&s.title),
        (w - 80) as f32,
        (band - 62) as f32,
        2,
        0.9,
        60.0,
    );
    let block = crate::text::block_height(&f, 0.9);
    d.lines(
        &f,
        40,
        w - 80,
        (band as f32 - block) / 2.0 + 4.0,
        0.9,
        Align::Left,
        INK,
    );
    let scene = Rect::new(27, band, (w - 54) as u32, (h - band - 27) as u32);
    d.canvas.fill(scene, INK);
    d.canvas.fill(scene.grow(-4), ground);
    let fill = |c: Colour| if ground == c { PAPER } else { c };
    let ink_on = |c: Colour| if c == PAPER { INK } else { PAPER };
    let red = if ground == Colour::Red {
        INK
    } else {
        Colour::Red
    };
    if d.portrait {
        reel(d, (600.0, 740.0), 372.0);
        tape_box(d, s, Rect::new(135, 810, 930, 720), card);
    } else {
        reel(d, (473.0, 703.0), 400.0);
        tape_box(d, s, Rect::new(743, 327, 766, 800), card);
    }
    tag(
        d,
        state(s),
        scene.right() - 17,
        scene.y + 18,
        Align::Right,
        Some(red),
        ink_on(red),
    );
    let green = fill(Colour::Green);
    let label = tag(
        d,
        &caps(&s.service),
        56,
        // In portrait the box is across the foot: the service is at the top.
        if d.portrait {
            scene.y + 22
        } else {
            scene.bottom() - 34 - 56 - 16
        },
        Align::Left,
        Some(green),
        INK,
    );
    d.canvas.outline(label.grow(4), 4, INK);
}

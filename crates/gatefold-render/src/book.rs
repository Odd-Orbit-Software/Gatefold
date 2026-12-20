//! Now-playing scenes for audiobooks that show the book as an object. The
//! drawings come from the approved mockups in docs/planning/mockups/themes.
//!
//! - **Library book**: a library book in a corner view, with a class label
//!   on its spine and its card on its cover. The card has the title, the
//!   author, the reader, the series and a date stamp.
//!
//! - **Paperback**: a paperback from the front, with its spine at the left
//!   and stickers on its cover. The title and the credits are large at the
//!   right.
//!
//! - **Open book**: the book open at its title page, with a ribbon. The
//!   cover is a plate on the left page, at its own shape.
//!
//! A cover that is not the shape of a book is not cut and not stretched.
//! It sits at the top of the front of the book at its own shape. The cloth
//! of the binding shows under it.

use gatefold_panel::Colour;
use image::RgbImage;

use crate::canvas::Rect;
use crate::cassette::{Face, flat, turned};
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::spoken::{Spoken, clean, cover_title, ink_of, number};
use crate::text::{Font, Style, caps, fit_box, fit_line, shape};
use crate::{Fit, fit as fit_image, tone};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// The widest and the narrowest shape (width ÷ height) of a cover that
/// fills the front of a book.
const BOOK_SHAPES: std::ops::RangeInclusive<f32> = 0.6..=0.75;

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.01)
}

fn state(s: &Spoken) -> &'static str {
    if s.paused { "PAUSED" } else { "NOW LISTENING" }
}

/// Where the cover goes on the front of a book, `w` × `h`. A cover of a
/// book shape fills the front. A different cover is a plate at its own
/// shape, with the cloth of the binding around it.
fn cover_place(art: &RgbImage, w: u32, h: u32) -> Rect {
    let shape = art.width() as f32 / art.height().max(1) as f32;
    if BOOK_SHAPES.contains(&shape) {
        return Rect::new(0, 0, w, h);
    }
    let m = (w as f32 * 0.085) as u32;
    let (max_w, max_h) = (w - 2 * m, h - 2 * m);
    let (pw, ph) = if max_w as f32 / shape <= max_h as f32 {
        (max_w, (max_w as f32 / shape) as u32)
    } else {
        ((max_h as f32 * shape) as u32, max_h)
    };
    Rect::new(((w - pw) / 2) as i32, m as i32, pw.max(1), ph.max(1))
}

/// The cloth front of a library binding, flat: a double rule in gilt, and
/// the title and the author in gilt from `top` down. The card hides the
/// right of the front, so the words stay at the left.
fn cloth_front(d: &mut Draw, s: &Spoken, cloth: Colour, top: i32) {
    let (w, h) = (d.w(), d.h());
    let gilt = Colour::Yellow;
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), cloth);
    let m = (w as f32 * 0.035) as i32;
    let all = Rect::new(0, 0, w as u32, h as u32);
    d.canvas.outline(all.grow(-m), 5, gilt);
    d.canvas.outline(all.grow(-m - 12), 2, gilt);
    let x = (w as f32 * 0.085) as i32;
    let foot = h - x;
    let room = foot - top;
    if room < 110 {
        return;
    }
    // With the plate over them, the words have less than half the width.
    let tw = if top > h / 3 {
        (w as f32 * 0.35) as i32
    } else {
        (w as f32 * 0.58) as i32
    };
    let by = clean(&s.by);
    let by_h = if by.is_some() { 70.0 } else { 0.0 };
    let f = fit_box(
        display((w as f32 * 0.16).min(room as f32 * 0.3)),
        &caps(&cover_title(s)),
        tw as f32,
        (room as f32 - by_h).max(40.0),
        4,
        0.92,
        36.0,
    );
    let base = d.lines(&f, x, tw, top as f32, 0.92, Align::Left, gilt);
    if let Some(by) = by
        && base + 66.0 <= foot as f32
    {
        d.canvas
            .fill(Rect::new(x, base as i32 + 18, (tw / 3) as u32, 4), gilt);
        let (st, t) = fit_line(Style::new(Font::Bold, 34.0), &by, tw as f32, 28.0);
        d.line(
            st,
            &t,
            x,
            tw,
            base + 40.0 + st.cap_height(),
            Align::Left,
            gilt,
        );
    }
}

/// A label for the top of the scene: capitals on white in a frame of one
/// ink. `x` is the left edge, or the right edge for `Align::Right`.
fn frame_label(d: &mut Draw, text: &str, x: i32, y: i32, a: Align, frame: Colour, max_w: i32) {
    let (s, text) = fit_line(display(46.0).tracked(0.12), text, (max_w - 80) as f32, 34.0);
    let tw = shape(s, &text).width - s.px * s.tracking;
    let (w, h) = (tw as i32 + 80, 94);
    let left = if a == Align::Right { x - w } else { x };
    let r = Rect::new(left, y, w as u32, h as u32);
    d.canvas.fill(r, INK);
    d.canvas.fill(r.grow(-3), frame);
    d.canvas.fill(r.grow(-11), INK);
    d.canvas.fill(r.grow(-14), PAPER);
    shape(s, &text).draw(
        &mut d.canvas,
        (left + 40) as f32,
        y as f32 + (h as f32 + s.cap_height()) / 2.0,
        INK,
    );
}

/// The three letters on the spine label of a library book: the start of
/// the family name of the author.
fn class_mark(s: &Spoken) -> Option<String> {
    let by = clean(&s.by)?;
    let family = by.split_whitespace().last()?;
    let mark: String = family
        .chars()
        .filter(|c| c.is_alphabetic())
        .take(3)
        .flat_map(char::to_uppercase)
        .collect();
    (!mark.is_empty()).then_some(mark)
}

/// The library card, flat: the title, then a row for the author, the
/// reader and the series, on ruled lines.
fn card(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    let m = (w as f32 * 0.07) as i32;
    let inner = w - 2 * m;
    let head_h = h as f32 * 0.27;
    let f = fit_box(
        display(head_h * 0.46),
        &caps(&s.title),
        inner as f32,
        head_h - 30.0,
        2,
        0.92,
        34.0,
    );
    d.lines(&f, m, inner, 26.0, 0.92, Align::Left, INK);
    let mut y = head_h as i32;
    d.canvas.fill(Rect::new(0, y, w as u32, 3), INK);
    d.canvas.fill(Rect::new(0, y + 8, w as u32, 3), INK);
    let series = clean(&s.series).map(|series| match number(&s.part) {
        Some(n) => format!("{} · No {n}", caps(&series)),
        None => caps(&series),
    });
    // A row shows the name alone if the words before it do not fit.
    let rows = [
        clean(&s.by).map(|a| (format!("WRITTEN BY {a}"), a)),
        clean(&s.narrator).map(|n| (format!("READ BY {n}"), n)),
        series.map(|t| (t.clone(), t)),
    ];
    let row_h = (h as f32 * 0.112) as i32;
    let style = display((row_h as f32 * 0.62).max(28.0));
    y += 11;
    for (full, short) in rows.into_iter().flatten() {
        let fits = shape(style.with_px(28.0), &full).width <= inner as f32;
        let (st, t) = fit_line(style, if fits { &full } else { &short }, inner as f32, 28.0);
        let base = y as f32 + (row_h as f32 + st.cap_height()) / 2.0;
        d.line(st, &t, m, inner, base, Align::Left, INK);
        y += row_h;
        d.canvas.fill(Rect::new(0, y, w as u32, 3), INK);
    }
    while y + row_h < h {
        y += row_h;
        d.canvas.fill(Rect::new(0, y, w as u32, 3), INK);
    }
    d.canvas
        .outline(Rect::new(0, 0, w as u32, h as u32), 5, INK);
}

/// The library book of the mockup. `t` puts a point of the mockup on the
/// panel, and `k` is the size of one mockup pixel.
fn library_book(
    d: &mut Draw,
    s: &Spoken,
    ground: Colour,
    k: f32,
    t: impl Fn((f32, f32)) -> (f32, f32),
) {
    // The corners, from the mockup. The cover: top left, top right, bottom
    // right, bottom left. The spine is at the left of the cover. It is
    // flat: the book is a box, and its thickness goes down the panel.
    const COVER: [(f32, f32); 4] = [
        (258.0, 270.0),
        (640.0, 165.0),
        (970.0, 578.0),
        (520.0, 692.0),
    ];
    const SPINE: [(f32, f32); 4] = [
        (250.0, 328.0),
        (258.0, 270.0),
        (520.0, 692.0),
        (510.0, 765.0),
    ];
    const PAGES: [(f32, f32); 4] = [
        (518.0, 704.0),
        (969.0, 589.0),
        (967.0, 630.0),
        (512.0, 753.0),
    ];
    const BACK: [(f32, f32); 4] = [
        (512.0, 753.0),
        (967.0, 630.0),
        (966.0, 640.0),
        (510.0, 765.0),
    ];
    let cloth = if ground == Colour::Blue {
        Colour::Red
    } else {
        Colour::Blue
    };
    let line = |d: &mut Draw, a: (f32, f32), b: (f32, f32), w: f32| {
        shapes::line(&mut d.canvas, t(a), t(b), w * k, INK);
    };

    // The shadow: dark grey on the ground, down and to the left.
    let hull = [SPINE[0], COVER[0], COVER[1], COVER[2], BACK[2], BACK[3]];
    let shadow: Vec<(f32, f32)> = hull.iter().map(|&(x, y)| t((x - 20.0, y + 20.0))).collect();
    shapes::polygon(&mut d.canvas, &shadow, |x, y| {
        if (x + y) % 2 == 0 { INK } else { ground }
    });

    // The edge that faces the viewer: the front board, the pages and the
    // back board. The boards go a little past the pages: at the open edge,
    // and toward the viewer, where the top of the back board shows under
    // the pages. At the other end, the thickness of the spine shows.
    let along =
        |a: (f32, f32), b: (f32, f32), s: f32| (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s);
    let back_dir = (COVER[1].0 - COVER[2].0, COVER[1].1 - COVER[2].1);
    let len = (back_dir.0 * back_dir.0 + back_dir.1 * back_dir.1).sqrt();
    let recess = 7.0 / len;
    let set_back = |p: (f32, f32)| (p.0 + back_dir.0 * recess, p.1 + back_dir.1 * recess);
    let (spine_end, open_end) = (0.035, 0.965);
    let leaves = [
        along(PAGES[0], PAGES[1], spine_end),
        along(PAGES[0], PAGES[1], open_end),
        along(PAGES[3], PAGES[2], open_end),
        along(PAGES[3], PAGES[2], spine_end),
    ]
    .map(set_back);
    // Where the pages hide the edge of the back board that goes back
    // along the open edge.
    let edge = (leaves[1].0 - leaves[2].0, leaves[1].1 - leaves[2].1);
    let from = (leaves[2].0 - PAGES[2].0, leaves[2].1 - PAGES[2].1);
    let den = back_dir.0 * edge.1 - back_dir.1 * edge.0;
    let reach = ((from.0 * edge.1 - from.1 * edge.0) / den).max(0.0);
    let hidden = (
        PAGES[2].0 + back_dir.0 * reach,
        PAGES[2].1 + back_dir.1 * reach,
    );
    let fill = |d: &mut Draw, q: &[(f32, f32)]| {
        let q: Vec<(f32, f32)> = q.iter().map(|&p| t(p)).collect();
        shapes::polygon(&mut d.canvas, &q, |_, _| cloth);
    };
    fill(d, &BACK);
    // The top of the back board, and the thickness of the spine.
    fill(d, &[leaves[3], leaves[2], PAGES[2], PAGES[3]]);
    shapes::triangle(&mut d.canvas, [leaves[2], hidden, PAGES[2]].map(&t), cloth);
    let (pw, ph) = ((430.0 * k) as u32, (42.0 * k) as u32);
    let mut pages = flat(d, pw, ph);
    for y in 0..(ph as i32 / 4) {
        for x in 0..pw as i32 {
            if (x + y) % 2 == 0 && y % 2 == 0 {
                pages.canvas.set(x, y, INK);
            }
        }
    }
    for (v, from, to) in [(0.5, 0.1, 0.9), (0.75, 0.03, 0.62)] {
        pages.canvas.fill(
            Rect::new(
                (pw as f32 * from) as i32,
                (ph as f32 * v) as i32,
                (pw as f32 * (to - from)) as u32,
                3,
            ),
            INK,
        );
    }
    Face::new(leaves.map(&t), pw as f32, ph as f32).paint(d, &pages.canvas);
    line(d, PAGES[2], hidden, 2.0);
    line(d, leaves[3], leaves[2], 2.0);
    // The end of the spine is level with the edges of the boards, so it
    // hides the start of the pages.
    let spine_face = [
        PAGES[0],
        along(PAGES[0], PAGES[1], spine_end),
        along(PAGES[3], PAGES[2], spine_end),
        PAGES[3],
    ];
    fill(d, &spine_face);
    line(d, spine_face[1], spine_face[2], 2.0);
    // The cloth of the spine and of the boards is one piece: the lines
    // of the boards start at the end of the spine.
    line(d, spine_face[2], PAGES[2], 2.0);
    line(d, leaves[1], leaves[2], 2.0);
    fill(d, &[COVER[3], COVER[2], PAGES[1], PAGES[0]]);
    line(d, spine_face[1], PAGES[1], 2.0);
    line(d, BACK[3], BACK[2], 3.0);
    line(d, COVER[2], PAGES[1], 3.0);
    line(d, PAGES[2], BACK[2], 3.0);

    // The front of the book.
    let fh = (520.0 * k) as u32;
    let fw = (fh as f32 * 0.72) as u32;
    // A cover of a book shape fills the front. A different cover is a
    // plate on the cloth, with the title in gilt under it. With no cover,
    // the cloth has the title alone.
    let cover = Face::new(COVER.map(&t), fw as f32, fh as f32);
    let place = s.art.as_ref().map(|a| cover_place(a, fw, fh));
    let full = place.is_some_and(|r| r.h == fh);
    if !full {
        let mut front = flat(d, fw, fh);
        let top = match place {
            Some(r) => {
                let top = r.bottom() + 34;
                cloth_front(&mut front, s, cloth, top);
                front.canvas.fill(r.grow(5), INK);
                top
            }
            None => (fh as f32 * 0.12) as i32,
        };
        if place.is_none() {
            cloth_front(&mut front, s, cloth, top);
        }
        cover.paint(d, &front.canvas);
    }
    if let (Some(art), Some(r)) = (s.art.as_ref(), place) {
        let mut img = fit_image(art, r.w, r.h, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        cover.part(r).paint_photo(d, &img);
    }

    // On the cover: the light on the fold. Green is the ink that the face
    // does not copy.
    let (fwi, fhi) = (fw as i32, fh as i32);
    let at = |u: f32, v: f32| ((fwi as f32 * u) as i32, (fhi as f32 * v) as i32);
    let part = |u0: f32, v0: f32, u1: f32, v1: f32| {
        let (x0, y0) = at(u0, v0);
        let (x1, y1) = at(u1, v1);
        Rect::new(x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)
    };
    let key = Colour::Green;
    let mut over = flat(d, fw, fh);
    over.canvas.fill(Rect::new(0, 0, fw, fh), key);
    over.canvas.fill(part(0.02, 0.03, 0.032, 0.72), PAPER);
    if full {
        cover.paint_only(d, &over.canvas, PAPER);
    }

    // The spine: the cloth and the class label.
    let (sw, sh) = ((fh as f32 * 0.13) as u32, fh);
    let mut spine = flat(d, sw, sh);
    spine.canvas.fill(Rect::new(0, 0, sw, sh), cloth);
    if let Some(mark) = class_mark(s) {
        let lab = Rect::new(
            (sw as f32 * 0.1) as i32,
            (sh as f32 * 0.06) as i32,
            (sw as f32 * 0.8) as u32,
            (sh as f32 * 0.3) as u32,
        );
        spine.canvas.fill(lab, INK);
        spine.canvas.fill(lab.grow(-4), PAPER);
        let st = display(lab.w as f32 * 0.95);
        let len = (shape(st, &mark).width as i32).min(lab.h as i32 - 24);
        spine.spine_text(
            st,
            &mark,
            lab.x,
            lab.y + (lab.h as i32 - len) / 2,
            len,
            lab.w as i32,
            INK,
        );
    }
    Face::new(SPINE.map(&t), sw as f32, sh as f32).paint(d, &spine.canvas);

    // The lines of the book.
    for q in [COVER, SPINE] {
        for i in 0..4 {
            line(d, q[i], q[(i + 1) % 4], 3.0);
        }
    }

    // The card lies on the book, with the date stamp of the library.
    let (cw, ch) = ((234.0 * k) as u32, (330.0 * k) as u32);
    let mut c = flat(d, cw, ch);
    card(&mut c, s);
    Face::new(
        turned(t((800.0, 410.0)), cw as f32, ch as f32, -9.3),
        cw as f32,
        ch as f32,
    )
    .paint(d, &c.canvas);
    // The stamp is in the space under the rows, and stays on the card.
    due_stamp(d, s, t((784.0, 508.0)), cw as f32 * 0.84);
}

/// The date stamp on the card, in red and turned a little: DUE DATE, a
/// date and the service. `c` is its centre.
fn due_stamp(d: &mut Draw, s: &Spoken, c: (f32, f32), max_w: f32) {
    let small = Style::new(Font::Bold, 28.0).tracked(0.1);
    let inner = max_w - 44.0;
    let mut lines = vec![fit_line(small, "DUE DATE", inner, 28.0)];
    if let Some(due) = clean(&s.due) {
        lines.push(fit_line(display(48.0).tracked(0.04), &due, inner, 34.0));
    }
    // The service is in the narrow capitals, so that a long name fits.
    lines.push(fit_line(
        display(32.0).tracked(0.05),
        &caps(&s.service),
        inner,
        28.0,
    ));
    let width = |st: Style, t: &str| shape(st, t).width - st.px * st.tracking;
    let widest = lines
        .iter()
        .map(|(st, t)| width(*st, t))
        .fold(0.0, f32::max);
    let (pad, gap) = (20.0, 15.0);
    let text_h: f32 =
        lines.iter().map(|(st, _)| st.cap_height()).sum::<f32>() + gap * (lines.len() as f32 - 1.0);
    let (w, h) = (
        (widest + 2.0 * pad + 12.0) as u32,
        (text_h + 2.0 * pad + 12.0) as u32,
    );
    let mut f = flat(d, w, h);
    f.canvas.outline(Rect::new(0, 0, w, h), 6, Colour::Red);
    let mut base = 6.0 + pad;
    for (st, text) in &lines {
        base += st.cap_height();
        let x = (w as f32 - width(*st, text)) / 2.0;
        shape(*st, text).draw(&mut f.canvas, x, base, Colour::Red);
        base += gap;
    }
    Face::new(turned(c, w as f32, h as f32, -4.3), w as f32, h as f32).paint_only(
        d,
        &f.canvas,
        Colour::Red,
    );
}

/// A library book with its card: the scene of the approved mockup.
pub(crate) fn library(d: &mut Draw, s: &Spoken) {
    let ground = match ink_of(s, Colour::Yellow) {
        c if c == PAPER || c == INK => Colour::Yellow,
        c => c,
    };
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let frame = |c: Colour| if ground == c { INK } else { c };
    let m = if d.portrait { 60 } else { 95 };
    let half = (w - 2 * m - 40) / 2;
    frame_label(
        d,
        &caps(&s.service),
        m,
        54,
        Align::Left,
        frame(Colour::Blue),
        half,
    );
    frame_label(
        d,
        state(s),
        w - m,
        54,
        Align::Right,
        frame(Colour::Red),
        half,
    );
    if d.portrait {
        let k = 1.4;
        library_book(d, s, ground, k, |(x, y)| {
            ((x - 610.0) * k + 600.0, (y - 165.0) * k + 215.0)
        });
        // Under the book: the title and the credits, large.
        let fg = text_on(ground);
        let full = w - 2 * m;
        let f = fit_box(
            display(130.0),
            &caps(&s.title),
            full as f32,
            230.0,
            2,
            0.9,
            52.0,
        );
        let mut base = d.lines(&f, m, full, 1130.0, 0.9, Align::Left, fg);
        let series = clean(&s.series).map(|series| match number(&s.part) {
            Some(n) => format!("{} · No {n}", caps(&series)),
            None => caps(&series),
        });
        let rows = [
            clean(&s.by).map(|a| format!("WRITTEN BY {a}")),
            clean(&s.narrator).map(|n| format!("READ BY {n}")),
            series,
        ];
        for row in rows.into_iter().flatten() {
            let (st, t) = fit_line(display(58.0), &row, full as f32, 34.0);
            base += 30.0 + st.cap_height();
            d.line(st, &t, m, full, base, Align::Left, fg);
        }
    } else {
        let k = 1.7;
        library_book(d, s, ground, k, |(x, y)| ((x - 129.0) * k, (y - 97.0) * k));
    }
}

// ---------------------------------------------------------------- Paperback

/// A sticker with red capitals on white in a red line, turned a little.
/// One word is on each line. `c` is its centre.
fn state_sticker(d: &mut Draw, text: &str, c: (f32, f32)) {
    let st = display(46.0).tracked(0.03);
    let words: Vec<&str> = text.split(' ').collect();
    let widest = words.iter().map(|t| shape(st, t).width).fold(0.0, f32::max);
    let step = st.cap_height() + 14.0;
    let (w, h) = (
        (widest + 52.0) as u32,
        (step * words.len() as f32 - 14.0 + 46.0) as u32,
    );
    let mut f = flat(d, w, h);
    f.canvas.outline(Rect::new(0, 0, w, h), 7, Colour::Red);
    let mut base = 23.0 + st.cap_height();
    for word in words {
        f.line(st, word, 0, w as i32, base, Align::Centre, Colour::Red);
        base += step;
    }
    Face::new(turned(c, w as f32, h as f32, 5.0), w as f32, h as f32).paint(d, &f.canvas);
}

/// The paperback of the mockup, in its corner view: the fold between the
/// front and the spine is toward the viewer. `t` puts a point of the mockup
/// on the panel, and `k` is the size of one mockup pixel.
fn paperback_book(d: &mut Draw, s: &Spoken, k: f32, t: impl Fn((f32, f32)) -> (f32, f32)) {
    // The corners, from the mockup: top left, top right, bottom right,
    // bottom left.
    const FRONT: [(f32, f32); 4] = [(120.0, 63.0), (565.0, 89.0), (565.0, 786.0), (120.0, 833.0)];
    const SPINE: [(f32, f32); 4] = [(62.0, 84.0), (120.0, 63.0), (120.0, 833.0), (62.0, 802.0)];
    let part = number(&s.part);

    // The spine: the title from top to bottom, and the number at the foot.
    let (sw, sh) = ((64.0 * k) as u32, (770.0 * k) as u32);
    let mut spine = flat(d, sw, sh);
    spine.canvas.fill(Rect::new(0, 0, sw, sh), INK);
    let num_h = if part.is_some() {
        (sw as f32 * 1.5) as i32
    } else {
        0
    };
    let inset = (sh as f32 * 0.06) as i32;
    spine.spine_text(
        display(sw as f32 * 0.62),
        &caps(&s.title),
        0,
        inset,
        sh as i32 - 2 * inset - num_h,
        sw as i32,
        PAPER,
    );
    if let Some(n) = &part {
        let (st, t) = fit_line(display(sw as f32 * 0.8), n, sw as f32 - 16.0, 36.0);
        let base = (sh as i32 - inset) as f32;
        spine.line(st, &t, 0, sw as i32, base, Align::Centre, PAPER);
    }
    Face::new(SPINE.map(&t), sw as f32, sh as f32).paint(d, &spine.canvas);

    // The front. A cover of a book shape fills it. A different cover is at
    // the top at its own shape, over a band of one ink with the title.
    let fh = (770.0 * k) as u32;
    let fw = (fh as f32 * 0.66) as u32;
    let all = Rect::new(0, 0, fw, fh);
    let cover = Face::new(FRONT.map(&t), fw as f32, fh as f32);
    let shape_of = |a: &RgbImage| a.width() as f32 / a.height().max(1) as f32;
    let mut front = flat(d, fw, fh);
    let plate = match s.art.as_ref() {
        Some(art) if BOOK_SHAPES.contains(&shape_of(art)) => Some(all),
        Some(art) => {
            let sh = shape_of(art);
            let (pw, ph) = if fw as f32 / sh <= fh as f32 {
                (fw, (fw as f32 / sh) as u32)
            } else {
                ((fh as f32 * sh) as u32, fh)
            };
            let band = match ink_of(s, INK) {
                c if c == PAPER => INK,
                c => c,
            };
            front.canvas.fill(all, band);
            let plate = Rect::new((fw - pw) as i32 / 2, 0, pw.max(1), ph.max(1));
            let below = Rect::new(0, plate.bottom(), fw, fh - plate.bottom() as u32);
            if below.h >= 150 {
                front.canvas.fill(Rect::new(0, below.y, fw, 5), INK);
                let fg = text_on(band);
                let m = (fw as f32 * 0.075) as i32;
                let w = fw as i32 - 2 * m;
                let by = clean(&s.by).map(|a| format!("by {a}"));
                let by_h = if by.is_some() { 70.0 } else { 0.0 };
                let f = fit_box(
                    display(below.h as f32 * 0.3),
                    &caps(&s.title),
                    w as f32,
                    below.h as f32 - 2.0 * m as f32 - by_h,
                    3,
                    0.92,
                    40.0,
                );
                let base = front.lines(&f, m, w, (below.y + m) as f32, 0.92, Align::Left, fg);
                if let Some(by) = by {
                    let (st, t) = fit_line(Style::new(Font::Bold, 44.0), &by, w as f32, 30.0);
                    let base = base + 30.0 + st.cap_height();
                    front.line(st, &t, m, w, base, Align::Left, fg);
                }
            }
            Some(plate)
        }
        None => {
            front.art_or_title(None, all, Colour::Blue, &cover_title(s));
            None
        }
    };
    cover.paint(d, &front.canvas);
    if let (Some(art), Some(r)) = (s.art.as_ref(), plate) {
        let mut img = fit_image(art, r.w, r.h, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        cover.part(r).paint_photo(d, &img);
    }
    // The fold beside the spine: a dotted line.
    let fold = fw as f32 * 0.055;
    let (a, b) = (cover.at(fold, 6.0), cover.at(fold, fh as f32 - 6.0));
    let steps = (b.1 - a.1) as i32;
    for i in (0..steps).step_by(2) {
        let f = i as f32 / steps as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        d.canvas.set(x as i32, y as i32, INK);
        d.canvas.set(x as i32 + 1, y as i32, INK);
    }
    for q in [FRONT, SPINE] {
        for i in 0..4 {
            shapes::line(&mut d.canvas, t(q[i]), t(q[(i + 1) % 4]), 3.0 * k, INK);
        }
    }

    // The stickers: the state, and the number in the series.
    let at = |fx: f32, fy: f32| cover.at(fw as f32 * fx, fh as f32 * fy);
    state_sticker(d, state(s), at(0.78, 0.115));
    if let Some(n) = part {
        let (cx, cy) = at(0.83, 0.57);
        let r = 78.0 * (k / 1.333).max(0.9);
        d.canvas.disc(cx, cy, r, Colour::Red);
        let label = Style::new(Font::Bold, 30.0).tracked(0.08);
        let (ns, nt) = fit_line(display(r * 0.95), &n, r * 1.4, 40.0);
        let total = label.cap_height() + 12.0 + ns.cap_height();
        let base = cy - total / 2.0 + label.cap_height();
        let (x, w) = ((cx - r) as i32, (2.0 * r) as i32);
        d.line(label, "BOOK", x, w, base, Align::Centre, PAPER);
        let base = base + 12.0 + ns.cap_height();
        d.line(ns, &nt, x, w, base, Align::Centre, PAPER);
    }
}

/// The service in white capitals on a blue box. `right` is its right edge.
fn service_box(d: &mut Draw, s: &Spoken, right: i32, y: i32, max_w: i32) {
    let (st, text) = fit_line(
        Style::new(Font::Bold, 34.0).tracked(0.2),
        &caps(&s.service),
        (max_w - 60) as f32,
        28.0,
    );
    let tw = shape(st, &text).width - st.px * st.tracking;
    let (w, h) = (tw as i32 + 60, 72);
    let r = Rect::new(right - w, y, w as u32, h as u32);
    d.canvas.fill(r, Colour::Blue);
    d.canvas.outline(r.grow(-6), 3, PAPER);
    shape(st, &text).draw(
        &mut d.canvas,
        (r.x + 30) as f32,
        y as f32 + (h as f32 + st.cap_height()) / 2.0,
        PAPER,
    );
}

/// A credit under a rule: a label in wide capitals and a name. Returns the
/// y under the block.
fn credit_block(d: &mut Draw, label: &str, name: &str, x: i32, w: i32, y: i32, px: f32) -> i32 {
    d.canvas.fill(Rect::new(x, y, w as u32, 6), INK);
    let ls = Style::new(Font::Bold, 36.0).tracked(0.14);
    let lb = y as f32 + 34.0 + ls.cap_height();
    d.line(ls, label, x, w, lb, Align::Left, INK);
    let (ns, nt) = fit_line(Style::new(Font::Bold, px), name, w as f32, 40.0);
    let nb = lb + 22.0 + Style::new(Font::Bold, px).cap_height();
    d.line(ns, &nt, x, w, nb, Align::Left, INK);
    nb as i32 + 30
}

/// A paperback with stickers: the scene of the approved mockup.
pub(crate) fn paperback(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    let series = clean(&s.series).map(|series| match number(&s.part) {
        Some(n) => format!("{series} · No {n}"),
        None => series,
    });
    let credits: Vec<(&str, String)> = [
        ("READ BY", clean(&s.narrator)),
        ("WRITTEN BY", clean(&s.by)),
        ("SERIES", series),
    ]
    .into_iter()
    .filter_map(|(l, v)| v.map(|v| (l, v)))
    .collect();
    if d.portrait {
        let k = 1.0;
        paperback_book(d, s, k, |(x, y)| (x + 286.0, y + 77.0));
        service_box(d, s, w - 60, 54, 520);
        let (x, cw) = (60, w - 120);
        let f = fit_box(
            display(150.0),
            &caps(&s.title),
            cw as f32,
            230.0,
            2,
            0.9,
            56.0,
        );
        let base = d.lines(&f, x, cw, 960.0, 0.9, Align::Left, INK);
        // Two credits side by side, then the series across the width.
        let col = (cw - 40) / 2;
        let mut y = base as i32 + 44;
        for row in credits.chunks(2) {
            let mut foot = y;
            for (i, (label, name)) in row.iter().enumerate() {
                let (cx, bw) = if row.len() == 1 || *label == "SERIES" {
                    (x, cw)
                } else {
                    (x + i as i32 * (col + 40), col)
                };
                foot = credit_block(d, label, name, cx, bw, y, 60.0);
            }
            y = foot + 6;
        }
    } else {
        // The places come from the mockup (1200 × 896, here × 4/3).
        let k = 4.0 / 3.0;
        paperback_book(d, s, k, |(x, y)| (x * k, y * k));
        service_box(d, s, 1520, 75, 520);
        let (x, cw) = (813, 707);
        let px = if credits.len() > 2 { 76.0 } else { 92.0 };
        let block = 34.0 + 26.0 + 22.0 + Style::new(Font::Bold, px).cap_height() + 30.0 + 6.0;
        let top = 185.0;
        let room = 1090.0 - top - block * credits.len() as f32 - 40.0;
        let f = fit_box(
            display(250.0),
            &caps(&s.title),
            cw as f32,
            room,
            3,
            0.88,
            64.0,
        );
        let base = d.lines(&f, x, cw, top, 0.88, Align::Left, INK);
        let mut y = base as i32 + 44;
        for (label, name) in &credits {
            y = credit_block(d, label, name, x, cw, y, px);
        }
    }
}

// ---------------------------------------------------------------- Open book

/// The open book of the mockup. `k` is the size of one mockup pixel and
/// (`ox`, `oy`) is where the mockup's corner goes.
fn open_spread(d: &mut Draw, s: &Spoken, ground: Colour, k: f32, ox: f32, oy: f32) {
    let px = |v: f32| (v * k).round() as i32;
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        Rect::new(
            (ox + x * k).round() as i32,
            (oy + y * k).round() as i32,
            px(w).max(1) as u32,
            px(h).max(1) as u32,
        )
    };
    // The boards, then the pages with the edges of the leaves.
    shapes::round_rect(
        &mut d.canvas,
        rect(82.0, 95.0, 1035.0, 675.0),
        10.0 * k,
        INK,
    );
    let pages = rect(95.0, 105.0, 1010.0, 647.0);
    d.canvas.fill(pages, PAPER);
    for i in 0..3 {
        let off = px(4.0 + 6.0 * i as f32);
        for x in [pages.x + off, pages.right() - off - 2] {
            d.canvas.fill(Rect::new(x, pages.y, 2, pages.h), INK);
        }
    }
    // The gutter: shade at each side of the fold, and the fold.
    let stipple = |d: &mut Draw, r: Rect| {
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                if (x + y) % 2 == 0 {
                    d.canvas.set(x, y, INK);
                }
            }
        }
    };
    stipple(d, rect(585.0, 105.0, 13.0, 647.0));
    stipple(d, rect(666.0, 105.0, 13.0, 647.0));
    d.canvas.fill(rect(598.0, 105.0, 3.0, 647.0), INK);

    // The left page: the cover as a plate, at its own shape.
    let max = rect(146.0, 137.0, 419.0, 585.0);
    match s.art.as_ref() {
        Some(art) => {
            let shape = art.width() as f32 / art.height().max(1) as f32;
            let (pw, ph) = if max.w as f32 / shape <= max.h as f32 {
                (max.w, (max.w as f32 / shape) as u32)
            } else {
                ((max.h as f32 * shape) as u32, max.h)
            };
            let plate = Rect::new(
                max.x + (max.w - pw) as i32 / 2,
                max.y + (max.h - ph) as i32 / 2,
                pw.max(1),
                ph.max(1),
            );
            d.art(Some(art), plate, INK);
            d.canvas.outline(plate, 3, INK);
        }
        None => d.art_or_title(None, max, INK, &cover_title(s)),
    }

    // The right page: the title page, centred.
    let page = rect(680.0, 105.0, 410.0, 647.0);
    let m = px(22.0);
    let (x, w) = (page.x + m, page.w as i32 - 2 * m);
    let series = clean(&s.series).map(|series| match number(&s.part) {
        Some(n) => format!("{} · BOOK {n}", caps(&series)),
        None => caps(&series),
    });
    let series = series.map(|t| {
        fit_line(
            Style::new(Font::Bold, (26.0 * k).max(28.0)).tracked(0.16),
            &t,
            w as f32,
            28.0,
        )
    });
    let credit = display((36.0 * k).max(34.0));
    let credits: Vec<(Style, String)> = [
        clean(&s.by).map(|a| format!("WRITTEN BY {a}")),
        clean(&s.narrator).map(|n| format!("READ BY {n}")),
    ]
    .into_iter()
    .flatten()
    .map(|t| fit_line(credit, &t, w as f32, 28.0))
    .collect();
    let step = credit.cap_height() + 22.0 * k;
    let series_h = series
        .as_ref()
        .map_or(0.0, |(st, _)| st.cap_height() + 46.0 * k);
    let credits_h = if credits.is_empty() {
        0.0
    } else {
        40.0 * k + step * credits.len() as f32
    };
    let ornament_h = 70.0 * k;
    let f = fit_box(
        display(96.0 * k),
        &caps(&s.title),
        w as f32,
        page.h as f32 * 0.86 - series_h - credits_h - ornament_h - 40.0 * k,
        4,
        0.9,
        44.0,
    );
    let title_h = crate::text::block_height(&f, 0.9);
    let total = series_h + title_h + 40.0 * k + credits_h + ornament_h;
    let mut y = page.y as f32 + (page.h as f32 - total) / 2.0;
    if let Some((st, t)) = &series {
        d.line(*st, t, x, w, y + st.cap_height(), Align::Centre, INK);
        y += series_h;
    }
    y = d.lines(&f, x, w, y, 0.9, Align::Centre, INK) + 36.0 * k;
    let cx = page.x + page.w as i32 / 2;
    d.canvas.fill(
        Rect::new(
            cx - px(55.0),
            y as i32,
            px(110.0) as u32,
            px(3.0).max(3) as u32,
        ),
        INK,
    );
    y += 40.0 * k;
    for (st, t) in &credits {
        d.line(*st, t, x, w, y + st.cap_height(), Align::Centre, INK);
        y += step;
    }
    // A printer's ornament: three diamonds.
    let oy2 = y + ornament_h * 0.55;
    for (dx, r) in [(-34.0, 7.0), (0.0, 11.0), (34.0, 7.0)] {
        let (c, r) = (cx as f32 + dx * k, r * k);
        shapes::polygon(
            &mut d.canvas,
            &[(c, oy2 - r), (c + r, oy2), (c, oy2 + r), (c - r, oy2)],
            |_, _| INK,
        );
    }

    // The ribbon: over the top of the boards, and out at the foot.
    let ribbon = if ground == Colour::Red {
        Colour::Yellow
    } else {
        Colour::Red
    };
    let r = rect(623.0, 90.0, 42.0, 738.0);
    shapes::round_rect(&mut d.canvas, r, 7.0 * k, INK);
    let inner = r.grow(-px(3.0).max(3));
    shapes::round_rect(&mut d.canvas, inner, 5.0 * k, ribbon);
    // The cut at its end.
    let (mid, foot) = ((r.x + r.right()) as f32 / 2.0, r.bottom() as f32);
    let notch = 24.0 * k;
    shapes::triangle(
        &mut d.canvas,
        [
            (r.x as f32, foot + 1.0),
            (r.right() as f32, foot + 1.0),
            (mid, foot - notch),
        ],
        ground,
    );
    let t = 3.0 * k;
    shapes::line(
        &mut d.canvas,
        (r.x as f32 + t / 2.0, foot),
        (mid, foot - notch),
        t,
        INK,
    );
    shapes::line(
        &mut d.canvas,
        (r.right() as f32 - t / 2.0, foot),
        (mid, foot - notch),
        t,
        INK,
    );
}

/// The state over the service on a white label. (`right`, `bottom`) is its
/// bottom right corner.
fn state_label(d: &mut Draw, s: &Spoken, right: i32, bottom: i32) {
    let st = Style::new(Font::Bold, 30.0).tracked(0.16);
    let lines = [state(s).to_string(), caps(&s.service)];
    let width = |t: &str| shape(st, t).width - st.px * st.tracking;
    let w = lines.iter().map(|t| width(t)).fold(0.0, f32::max) as i32 + 52;
    let row = 46;
    let r = Rect::new(
        right - w,
        bottom - 2 * row - 8,
        w as u32,
        (2 * row + 8) as u32,
    );
    d.canvas.fill(r, INK);
    d.canvas.fill(r.grow(-4), PAPER);
    d.canvas
        .fill(Rect::new(r.x + 14, r.y + 4 + row - 1, r.w - 28, 2), INK);
    for (i, t) in lines.iter().enumerate() {
        let base = (r.y + 4 + row * i as i32) as f32 + (row as f32 + st.cap_height()) / 2.0;
        d.line(st, t, r.x, w, base, Align::Centre, INK);
    }
}

/// An open book with a ribbon: the scene of the approved mockup.
pub(crate) fn open_book(d: &mut Draw, s: &Spoken) {
    let ground = match ink_of(s, Colour::Green) {
        c if c == PAPER || c == INK => Colour::Green,
        c => c,
    };
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    if d.portrait {
        // The book across the width, then the title and the credits.
        let k = 1.08;
        open_spread(d, s, ground, k, 600.0 - 599.5 * k, 90.0);
        let fg = text_on(ground);
        let (x, cw) = (60, w - 120);
        let f = fit_box(
            display(150.0),
            &caps(&s.title),
            cw as f32,
            260.0,
            2,
            0.9,
            56.0,
        );
        let mut base = d.lines(&f, x, cw, 1090.0, 0.9, Align::Left, fg);
        let series = clean(&s.series).map(|series| match number(&s.part) {
            Some(n) => format!("{} · BOOK {n}", caps(&series)),
            None => caps(&series),
        });
        let rows = [
            clean(&s.by).map(|a| format!("WRITTEN BY {a}")),
            clean(&s.narrator).map(|n| format!("READ BY {n}")),
            series,
        ];
        for row in rows.into_iter().flatten() {
            let (st, t) = fit_line(display(58.0), &row, cw as f32 - 330.0, 34.0);
            base += 30.0 + st.cap_height();
            d.line(st, &t, x, cw, base, Align::Left, fg);
        }
    } else {
        let k = 4.0 / 3.0;
        open_spread(d, s, ground, k, 0.0, 0.0);
    }
    state_label(d, s, w - if d.portrait { 60 } else { 110 }, h - 42);
}

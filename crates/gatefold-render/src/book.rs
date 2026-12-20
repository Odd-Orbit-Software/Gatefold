//! Now-playing scenes for audiobooks that show the book as an object. The
//! drawings come from the approved mockups in docs/planning/mockups/themes.
//!
//! - **Library book**: a library book in a corner view, with a class label
//!   on its spine and its card on its cover. The card has the title, the
//!   author, the reader, the series and a date stamp.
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

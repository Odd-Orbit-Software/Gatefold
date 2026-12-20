//! Shapes that several scenes share: round rects and the dark grey of
//! moulded plastic.

use gatefold_panel::Colour;

use crate::canvas::{Canvas, Rect};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// True when the centre of pixel (`x`, `y`) is in `r` with round corners
/// of radius `rad`.
pub fn in_round_rect(x: i32, y: i32, r: Rect, rad: f32) -> bool {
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
pub fn round_rect(canvas: &mut Canvas, r: Rect, rad: f32, c: Colour) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if in_round_rect(x, y, r, rad) {
                canvas.set(x, y, c);
            }
        }
    }
}

/// Dark grey for the moulded details of the tape: black with one white
/// pixel in four. The panel has no grey ink. Never use it for text.
pub fn moulding(x: i32, y: i32) -> Colour {
    if x % 2 == 0 && y % 2 == 0 { PAPER } else { INK }
}

/// A frame line of `t` pixels in dark grey around the inside of a round
/// rect.
pub fn moulded_edge(canvas: &mut Canvas, r: Rect, rad: f32, t: i32) {
    let inner = Rect::new(r.x + t, r.y + t, r.w - 2 * t as u32, r.h - 2 * t as u32);
    let ri = (rad - t as f32).max(0.0);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if in_round_rect(x, y, r, rad) && !in_round_rect(x, y, inner, ri) {
                canvas.set(x, y, moulding(x, y));
            }
        }
    }
}

/// A line of `t` pixels in colour `c` around the inside of a round rect.
pub fn round_ring(canvas: &mut Canvas, r: Rect, rad: f32, t: i32, c: Colour) {
    let inner = Rect::new(r.x + t, r.y + t, r.w - 2 * t as u32, r.h - 2 * t as u32);
    let ri = (rad - t as f32).max(0.0);
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if in_round_rect(x, y, r, rad) && !in_round_rect(x, y, inner, ri) {
                canvas.set(x, y, c);
            }
        }
    }
}

/// A filled triangle. Pixel centres decide.
pub fn triangle(canvas: &mut Canvas, p: [(f32, f32); 3], c: Colour) {
    let edge = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| {
        (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
    };
    let x0 = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
    let x1 = p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
    let y0 = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
    let y1 = p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let e = [
                edge(p[0], p[1], px, py),
                edge(p[1], p[2], px, py),
                edge(p[2], p[0], px, py),
            ];
            if e.iter().all(|v| *v >= 0.0) || e.iter().all(|v| *v <= 0.0) {
                canvas.set(x, y, c);
            }
        }
    }
}

/// A straight line `t` pixels thick from `a` to `b`.
pub fn line(canvas: &mut Canvas, a: (f32, f32), b: (f32, f32), t: f32, c: Colour) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * t / 2.0, dx / len * t / 2.0);
    let p = [
        (a.0 + nx, a.1 + ny),
        (b.0 + nx, b.1 + ny),
        (b.0 - nx, b.1 - ny),
        (a.0 - nx, a.1 - ny),
    ];
    triangle(canvas, [p[0], p[1], p[2]], c);
    triangle(canvas, [p[0], p[2], p[3]], c);
}

/// A convex polygon. `paint` gives the colour of each pixel. Pixel centres
/// decide.
pub fn polygon(canvas: &mut Canvas, pts: &[(f32, f32)], paint: impl Fn(i32, i32) -> Colour) {
    let x0 = pts.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i32;
    let x1 = pts.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i32;
    let y0 = pts.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i32;
    let y1 = pts.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut sign = 0.0f32;
            let inside = (0..pts.len()).all(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                let e = (b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0);
                if e == 0.0 {
                    return true;
                }
                if sign == 0.0 {
                    sign = e.signum();
                }
                e.signum() == sign
            });
            if inside {
                canvas.set(x, y, paint(x, y));
            }
        }
    }
}

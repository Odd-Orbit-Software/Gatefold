//! Cassette scenes for music. Three layouts, each in landscape and portrait:
//!
//! - **Cassette and case**: the tape case stands with its paper insert to the
//!   front. The square cover is at the top of the insert, and the artist and
//!   the album are on the band under it and on the spine. The tape is out of
//!   its case, under the title.
//! - **Mixtape**: the cover, the tape with a hand-written label, and the
//!   paper insert as a ruled track list. An arrow marks the track that plays.
//! - **Tape deck**: the front of a hi-fi deck. The tape is in the door, and
//!   the key that is down tells the state.
//!
//! The rules of the other music layouts apply: no account names, solid text
//! at 28 px or more, states in words. The moulded details of the tape are
//! dark grey (see [`shapes::moulding`]). SIDE A and C90 on the label are
//! decoration, as T-120 is on the VHS label.

use std::f32::consts::TAU;

use gatefold_panel::Colour;

use crate::canvas::{Canvas, Rect};
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw, Scene, Track, cover_ink};
use crate::shapes::{self, moulding};
use crate::text::{self, Fitted, Font, Style, block_height, caps, fit_box, fit_line, shape};
use crate::{Fit, fit as fit_image, tone};
use image::RgbImage;

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// The shape of a compact cassette: height ÷ width.
const TAPE_SHAPE: f32 = 0.648;

fn small() -> Style {
    Style::new(Font::Bold, 30.0).tracked(0.18)
}

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.005)
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn state(scene: &Scene) -> &'static str {
    if scene.paused {
        "PAUSED"
    } else {
        "NOW PLAYING"
    }
}

/// What the label of a cassette shows.
pub(crate) struct TapeLabel {
    /// The large text at the top of the label.
    pub top: String,
    /// The line under the window.
    pub foot: Option<String>,
    pub paper: Colour,
    pub pen: Colour,
    /// What shows through the hubs and the holes of the shell: the ground
    /// behind the tape.
    pub through: Colour,
    /// A white strip behind the top text, for a hand-written label. The
    /// text is then in the bold font, on one line.
    pub strip: bool,
    /// More text after the top text, in red. Only with `strip`.
    pub accent: Option<String>,
    /// Show SIDE A and C90 beside the window.
    pub sides: bool,
}

/// A disc. `paint` gives the colour of each pixel.
fn disc_with(d: &mut Draw, cx: f32, cy: f32, r: f32, paint: impl Fn(i32, i32) -> Colour) {
    for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy <= r * r {
                d.canvas.set(x, y, paint(x, y));
            }
        }
    }
}

/// A compact cassette, label side up, `w` px wide at (`x`, `y`), traced
/// from the approved mockup. Returns its rect.
pub(crate) fn cassette(d: &mut Draw, x: i32, y: i32, w: i32, label: &TapeLabel) -> Rect {
    let wf = w as f32;
    let h = (wf * TAPE_SHAPE) as i32;
    let hf = h as f32;
    let px = |f: f32| x + (wf * f) as i32;
    let py = |f: f32| y + (hf * f) as i32;
    let fx = |f: f32| x as f32 + wf * f;
    let fy = |f: f32| y as f32 + hf * f;
    let r = Rect::new(x, y, w as u32, h as u32);

    // The shell, with a dark grey rim so that it shows on a black ground,
    // and a small tab on each side.
    for tab_x in [px(-0.012), px(0.988)] {
        let tab = Rect::new(tab_x, py(0.64), (wf * 0.024) as u32, (hf * 0.26) as u32);
        shapes::round_rect(&mut d.canvas, tab, wf * 0.008, INK);
        shapes::moulded_edge(&mut d.canvas, tab, wf * 0.008, 3);
    }
    shapes::round_rect(&mut d.canvas, r, wf * 0.026, INK);
    shapes::moulded_edge(&mut d.canvas, r, wf * 0.026, 5);

    // The label, with its top corners cut.
    let lab = Rect::new(
        px(0.052),
        py(0.083),
        (wf * 0.896) as u32,
        (hf * 0.64) as u32,
    );
    let cut = wf * 0.038;
    for yy in lab.y..lab.bottom() {
        for xx in lab.x..lab.right() {
            let (dx, dy) = ((xx - lab.x) as f32, (yy - lab.y) as f32);
            let from_right = (lab.right() - 1 - xx) as f32;
            if dx + dy >= cut
                && from_right + dy >= cut
                && shapes::in_round_rect(xx, yy, lab, wf * 0.008)
            {
                d.canvas.set(xx, yy, label.paper);
            }
        }
    }

    // The opening in the label.
    let opening = Rect::new(
        px(0.208),
        py(0.316),
        (wf * 0.584) as u32,
        (hf * 0.25) as u32,
    );
    shapes::round_rect(&mut d.canvas, opening, wf * 0.019, INK);
    let hub_y = fy(0.441);
    let hubs = [fx(0.29), fx(0.71)];
    // The clear window in the middle: the two tape packs, dark, with the
    // light between them and at its sides.
    let win = Rect::new(
        px(0.382),
        py(0.345),
        (wf * 0.238) as u32,
        (hf * 0.192) as u32,
    );
    let packs = [wf * 0.221, wf * 0.166];
    let half = win.h as f32 / 2.0;
    for yy in win.y..win.bottom() {
        for xx in win.x..win.right() {
            if !shapes::in_round_rect(xx, yy, win, wf * 0.008) {
                continue;
            }
            let (cx, cy) = (xx as f32 + 0.5, yy as f32 + 0.5);
            let on_pack = hubs.iter().zip(packs).any(|(&hx, pr)| {
                let (dx, dy) = (cx - hx, cy - hub_y);
                dx * dx + dy * dy <= pr * pr
            });
            // The light at each side of the window is widest at mid height.
            let t = (cy - (win.y as f32 + half)) / half;
            let side = wf * 0.013 * (1.0 - t * t);
            let lit = cx - (win.x as f32) < side || (win.right() as f32) - cx < side;
            d.canvas
                .set(xx, yy, if on_pack && !lit { INK } else { PAPER });
        }
    }
    shapes::moulded_edge(&mut d.canvas, win, wf * 0.008, 3);
    // The hubs: a white ring with eight teeth around what shows through.
    for hx in hubs {
        d.canvas.disc(hx, hub_y, wf * 0.058, PAPER);
        d.canvas.disc(hx, hub_y, wf * 0.049, label.through);
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            let (ca, sa) = (a.cos(), a.sin());
            let (r0, r1, hw) = (wf * 0.037, wf * 0.05, wf * 0.008);
            let p = |rad: f32, side: f32| (hx + ca * rad - sa * side, hub_y + sa * rad + ca * side);
            let q = [p(r0, -hw), p(r1, -hw), p(r1, hw), p(r0, hw)];
            shapes::triangle(&mut d.canvas, [q[0], q[1], q[2]], PAPER);
            shapes::triangle(&mut d.canvas, [q[0], q[2], q[3]], PAPER);
        }
    }

    // The foot of the shell: a raised trapezoid with the holes for the
    // capstans and the guides. The ground shows through the holes.
    let (ty0, ty1) = (hf * 0.76, hf - 6.0);
    let in_trap = |xx: i32, yy: i32, inset: f32| {
        let (ux, uy) = (xx as f32 - x as f32 + 0.5, yy as f32 - y as f32 + 0.5);
        if uy < ty0 + inset || uy > ty1 {
            return false;
        }
        let t = (uy - ty0) / (ty1 - ty0);
        let half = wf * (0.308 + 0.041 * t) - inset;
        (ux - wf / 2.0).abs() <= half
    };
    for yy in py(0.75)..(y + h) {
        for xx in px(0.14)..px(0.86) {
            if in_trap(xx, yy, 0.0) && !in_trap(xx, yy, 5.0) {
                d.canvas.set(xx, yy, moulding(xx, yy));
            }
        }
    }
    for s in [-1.0, 1.0] {
        d.canvas
            .disc(fx(0.5 + s * 0.24), fy(0.934), wf * 0.021, label.through);
        let sq = (wf * 0.036) as i32;
        let hole = Rect::new(
            fx(0.5 + s * 0.142) as i32 - sq / 2,
            fy(0.916) as i32 - sq / 2,
            sq as u32,
            sq as u32,
        );
        shapes::round_rect(&mut d.canvas, hole, wf * 0.008, label.through);
    }
    // The screws: one in each corner and one at the centre of the foot.
    for (sx, sy) in [
        (0.033, 0.05),
        (0.967, 0.05),
        (0.033, 0.937),
        (0.967, 0.937),
        (0.5, 0.833),
    ] {
        let (cx, cy) = (fx(sx), fy(sy));
        disc_with(d, cx, cy, wf * 0.017, moulding);
        d.canvas.disc(cx, cy, wf * 0.012, INK);
        disc_with(d, cx, cy, wf * 0.005, moulding);
    }

    // The text on the label, centred as in the mockup. The title is over
    // the window.
    let inset = (wf * 0.05) as i32;
    let zone_h = (opening.y - lab.y) as f32;
    if label.strip {
        let strip = Rect::new(
            lab.x + (wf * 0.03) as i32,
            lab.y + (zone_h * 0.16) as i32,
            lab.w - 2 * (wf * 0.03) as u32,
            (zone_h * 0.68) as u32,
        );
        shapes::round_rect(&mut d.canvas, strip, wf * 0.012, PAPER);
        let top = caps(&label.top);
        let all = match &label.accent {
            Some(a) => format!("{top} · {a}"),
            None => top.clone(),
        };
        let (s, line) = fit_line(
            Style::new(Font::Bold, (strip.h as f32 * 0.62).max(28.0)).tracked(0.02),
            &all,
            strip.w as f32 - wf * 0.05,
            28.0,
        );
        let left = strip.x as f32 + (strip.w as f32 - shape(s, &line).width) / 2.0;
        let base = strip.y as f32 + (strip.h as f32 + s.cap_height()) / 2.0;
        shape(s, &line).draw(&mut d.canvas, left, base, label.pen);
        // The accent in red, if the line was not cut.
        if let Some(a) = &label.accent
            && line == all
        {
            let tail = shape(s, &format!("· {a}"));
            let ax = left + shape(s, &all).width - tail.width;
            tail.draw(&mut d.canvas, ax, base, Colour::Red);
        }
    } else {
        let f = fit_box(
            display((hf * 0.15).min(110.0)),
            &caps(&label.top),
            (lab.w as i32 - 2 * inset) as f32,
            zone_h * 0.78,
            2,
            0.9,
            30.0,
        );
        let block = text::block_height(&f, 0.9);
        d.lines(
            &f,
            lab.x + inset,
            lab.w as i32 - 2 * inset,
            lab.y as f32 + (zone_h - block) / 2.0 + hf * 0.01,
            0.9,
            Align::Centre,
            label.pen,
        );
    }
    if label.sides {
        // The side at the left of the window, and the length at the right.
        let (side, side_text) = fit_line(
            display((hf * 0.09).max(30.0)),
            "SIDE A",
            (opening.x - lab.x) as f32 - 26.0,
            28.0,
        );
        d.line(
            side,
            &side_text,
            lab.x,
            opening.x - lab.x,
            hub_y + side.cap_height() / 2.0,
            Align::Centre,
            label.pen,
        );
        let len = display((hf * 0.12).max(30.0));
        d.line(
            len,
            "C90",
            opening.right(),
            lab.right() - opening.right(),
            hub_y + len.cap_height() / 2.0,
            Align::Centre,
            label.pen,
        );
    }
    if let Some(foot) = &label.foot {
        let zone_top = opening.bottom() as f32;
        let zone = lab.bottom() as f32 - zone_top;
        let (s, t) = fit_line(
            Style::new(Font::Bold, (hf * 0.1).clamp(28.0, 56.0)),
            foot,
            (lab.w as i32 - 2 * inset) as f32,
            28.0,
        );
        d.line(
            s,
            &t,
            lab.x + inset,
            lab.w as i32 - 2 * inset,
            zone_top + (zone + s.cap_height()) / 2.0,
            Align::Centre,
            label.pen,
        );
    }
    r
}

/// Condensed capitals on a postage stamp, as in the mockup: a perforated
/// edge, a fill, and a frame line inside. `x` is the left edge, or the right
/// edge for `Align::Right`. `ground` is the ink behind the stamp. Returns
/// the rect of the stamp.
fn stamp(d: &mut Draw, text: &str, x: i32, y: i32, a: Align, fill: Colour, ground: Colour) -> Rect {
    let s = display(40.0).tracked(0.2);
    let run = shape(s, text);
    let cap = s.cap_height();
    let (border, frame, pad_x, pad_y) = (13, 4, 22, 15);
    // The tracking leaves a space after the last letter: take it off.
    let text_w = run.width - s.px * s.tracking;
    let w = text_w as i32 + 2 * (border + frame + pad_x);
    let h = cap as i32 + 2 * (border + frame + pad_y);
    let left = if a == Align::Right { x - w } else { x };
    let r = Rect::new(left, y, w as u32, h as u32);
    d.canvas.fill(r, fill);
    // The perforations: half holes along each edge, at an even pitch.
    let hole = 5.5;
    let along = |len: i32| {
        let n = (len as f32 / 17.0).round().max(1.0);
        (n as i32, len as f32 / n)
    };
    let (nx, pitch_x) = along(w);
    for i in 0..nx {
        let cx = left as f32 + (i as f32 + 0.5) * pitch_x;
        d.canvas.disc(cx, y as f32, hole, ground);
        d.canvas.disc(cx, (y + h) as f32, hole, ground);
    }
    let (ny, pitch_y) = along(h);
    for i in 0..ny {
        let cy = y as f32 + (i as f32 + 0.5) * pitch_y;
        d.canvas.disc(left as f32, cy, hole, ground);
        d.canvas.disc((left + w) as f32, cy, hole, ground);
    }
    d.canvas.outline(r.grow(-border), frame as u32, INK);
    run.draw(
        &mut d.canvas,
        (left + border + frame + pad_x) as f32,
        y as f32 + (h as f32 + cap) / 2.0,
        INK,
    );
    r
}

/// The title, the artist and the next track in a column, from its top.
struct TitleBlock {
    title: Fitted,
    artist: Option<Fitted>,
    next: Option<(Style, String)>,
}

impl TitleBlock {
    /// From the title to the artist, and from there to the next track.
    const GAPS: (f32, f32) = (34.0, 30.0);

    /// A long artist on one line is not smaller than this part of its size.
    const ARTIST_ONE_LINE: f32 = 0.85;

    /// The block for a column of `w` × `h`. The block is never higher than
    /// the column: the tape is below it. The title has 62 % of the height.
    /// It has less when the artist and the next track need more than the
    /// remaining height. An artist of two lines goes on one line, a small
    /// quantity smaller, if that gives a larger title. If the title then
    /// loses letters, the artist gets one line at any size, and then the
    /// next track goes away. A step applies only if it shows the full
    /// title. If no step does, the block of the first step stays: a title
    /// that is too long for the column does not remove the artist or the
    /// next track.
    fn fit(scene: &Scene, w: f32, h: f32, max_px: f32) -> Self {
        let title = caps(&scene.now.title);
        let artist = clean(&scene.now.artist);
        let artist_style = Style::new(Font::Bold, (max_px * 0.42).clamp(34.0, 66.0));
        let artist_in = |lines: usize, min_px: f32| {
            artist
                .as_ref()
                .map(|a| fit_box(artist_style, a, w, 150.0, lines, 1.05, min_px))
        };
        let next = scene.next.as_ref().map(|n| {
            let line = format!("NEXT · {}", n.title);
            fit_line(Style::new(Font::Bold, 38.0), &line, w, 30.0)
        });
        let cut = |f: &Fitted| f.lines.last().is_some_and(|l| l.ends_with('…'));
        let block = |artist: Option<Fitted>, with_next: bool| {
            let mut b = Self {
                title: Fitted {
                    style: display(max_px),
                    lines: Vec::new(),
                },
                artist,
                next: next.clone().filter(|_| with_next),
            };
            let room = (h * 0.62).min(h - b.under());
            b.title = fit_box(display(max_px), &title, w, room, 3, 0.9, 56.0);
            b
        };

        let first = block(artist_in(2, 34.0), true);
        // The same artist on one line, if it stays near its size.
        let near = artist_in(1, artist_style.px * Self::ARTIST_ONE_LINE)
            .filter(|a| !cut(a) && first.artist.as_ref().is_some_and(|f| f.lines.len() > 1))
            .map(|a| block(Some(a), true))
            .filter(|b| {
                !cut(&b.title) && (cut(&first.title) || b.title.style.px > first.title.style.px)
            });
        if let Some(b) = near {
            return b;
        }
        if !cut(&first.title) {
            return first;
        }
        for with_next in [true, false] {
            let b = block(artist_in(1, 34.0), with_next);
            if !cut(&b.title) {
                return b;
            }
        }
        first
    }

    /// The height of the artist and the next track, with their gaps.
    fn under(&self) -> f32 {
        let artist = self
            .artist
            .as_ref()
            .map_or(0.0, |a| Self::GAPS.0 + block_height(a, 1.05));
        let next = self
            .next
            .as_ref()
            .map_or(0.0, |(s, _)| Self::GAPS.1 + s.cap_height());
        artist + next
    }

    /// From the top of the title to the last baseline.
    #[cfg(test)]
    fn height(&self) -> f32 {
        block_height(&self.title, 0.9) + self.under()
    }

    /// Draw the block in `col`. Returns the last baseline.
    fn draw(&self, d: &mut Draw, col: Rect, fg: Colour) -> f32 {
        let (x, w) = (col.x, col.w as i32);
        let mut base = d.lines(&self.title, x, w, col.y as f32, 0.9, Align::Left, fg);
        if let Some(a) = &self.artist {
            base = d.lines(a, x, w, base + Self::GAPS.0, 1.05, Align::Left, fg);
        }
        if let Some((s, t)) = &self.next {
            base += Self::GAPS.1 + s.cap_height();
            d.line(*s, t, x, w, base, Align::Left, fg);
        }
        base
    }
}

// ----------------------------------------------------------- Cassette and case

/// A flat picture laid on four corners of the panel, in perspective. The
/// corners are top left, top right, bottom right and bottom left.
pub(crate) struct Face {
    pts: [(f32, f32); 4],
    /// From a panel point to the unit square of the picture.
    inv: [f32; 9],
    /// From the unit square of the picture to a panel point.
    fwd: [f32; 8],
    w: f32,
    h: f32,
}

impl Face {
    pub(crate) fn new(pts: [(f32, f32); 4], w: f32, h: f32) -> Self {
        let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = pts;
        let (dx1, dx2, sx) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
        let (dy1, dy2, sy) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
        let den = dx1 * dy2 - dx2 * dy1;
        let g = (sx * dy2 - dx2 * sy) / den;
        let hh = (dx1 * sy - sx * dy1) / den;
        let (a, b, c) = (x1 - x0 + g * x1, x3 - x0 + hh * x3, x0);
        let (d, e, f) = (y1 - y0 + g * y1, y3 - y0 + hh * y3, y0);
        // The adjugate is the inverse up to a factor, which divides out.
        let inv = [
            e - f * hh,
            c * hh - b,
            b * f - c * e,
            f * g - d,
            a - c * g,
            c * d - a * f,
            d * hh - e * g,
            b * g - a * hh,
            a * e - b * d,
        ];
        Self {
            pts,
            inv,
            fwd: [a, b, c, d, e, f, g, hh],
            w,
            h,
        }
    }

    /// The panel point of picture pixel (u, v).
    pub(crate) fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let [a, b, c, d, e, f, g, h] = self.fwd;
        let (u, v) = (u / self.w, v / self.h);
        let k = g * u + h * v + 1.0;
        ((a * u + b * v + c) / k, (d * u + e * v + f) / k)
    }

    /// A rect of the picture as a face of its own, `r.w` × `r.h`.
    pub(crate) fn part(&self, r: Rect) -> Face {
        let (x0, y0) = (r.x as f32, r.y as f32);
        let (x1, y1) = (r.right() as f32, r.bottom() as f32);
        Face::new(
            [
                self.at(x0, y0),
                self.at(x1, y0),
                self.at(x1, y1),
                self.at(x0, y1),
            ],
            r.w as f32,
            r.h as f32,
        )
    }

    /// The picture pixel under the centre of panel pixel (x, y), if any.
    fn uv(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let m = &self.inv;
        let k = m[6] * px + m[7] * py + m[8];
        let u = (m[0] * px + m[1] * py + m[2]) / k * self.w;
        let v = (m[3] * px + m[4] * py + m[5]) / k * self.h;
        (u >= 0.0 && v >= 0.0 && u < self.w && v < self.h).then_some((u, v))
    }

    /// The panel pixels that can be on the face.
    fn bounds(&self) -> Rect {
        let x0 = self
            .pts
            .iter()
            .map(|p| p.0)
            .fold(f32::MAX, f32::min)
            .floor() as i32;
        let x1 = self.pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
        let y0 = self
            .pts
            .iter()
            .map(|p| p.1)
            .fold(f32::MAX, f32::min)
            .floor() as i32;
        let y1 = self.pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        Rect::new(x0, y0, (x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32)
    }

    /// Copy a flat drawing onto the face.
    pub(crate) fn paint(&self, d: &mut Draw, flat: &Canvas) {
        let r = self.bounds();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                if let Some((u, v)) = self.uv(x, y)
                    && let Some(c) = flat.get(u as i32, v as i32).and_then(Colour::from_code)
                {
                    d.canvas.set(x, y, c);
                }
            }
        }
    }

    /// Copy a flat drawing onto the face. `ink` gives the ink of each panel
    /// pixel from the ink of the drawing, or None to leave the pixel.
    pub(crate) fn paint_with(
        &self,
        d: &mut Draw,
        flat: &Canvas,
        ink: impl Fn(i32, i32, Colour) -> Option<Colour>,
    ) {
        let r = self.bounds();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                if let Some((u, v)) = self.uv(x, y)
                    && let Some(c) = flat.get(u as i32, v as i32).and_then(Colour::from_code)
                    && let Some(c) = ink(x, y, c)
                {
                    d.canvas.set(x, y, c);
                }
            }
        }
    }

    /// Copy only the pixels of one ink of a flat drawing onto the face.
    pub(crate) fn paint_only(&self, d: &mut Draw, flat: &Canvas, only: Colour) {
        let r = self.bounds();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                if let Some((u, v)) = self.uv(x, y)
                    && flat.get(u as i32, v as i32) == Some(only.code())
                {
                    d.canvas.set(x, y, only);
                }
            }
        }
    }

    /// Lay a photo on the top of the face, at the photo's own height in
    /// picture pixels, then dither it there. The photo is turned before the
    /// dither, so that the dither pattern stays even.
    pub(crate) fn paint_photo(&self, d: &mut Draw, photo: &RgbImage) {
        let r = self.bounds();
        let mut img = RgbImage::new(r.w.max(1), r.h.max(1));
        let (pw, ph) = (photo.width(), photo.height());
        for y in 0..r.h as i32 {
            for x in 0..r.w as i32 {
                if let Some((u, v)) = self.uv(r.x + x, r.y + y)
                    && (v as u32) < ph
                {
                    let px = *photo.get_pixel((u as u32).min(pw - 1), v as u32);
                    img.put_pixel(x as u32, y as u32, px);
                }
            }
        }
        let inside = |x: i32, y: i32| self.uv(x, y).is_some_and(|(_, v)| (v as u32) < ph);
        d.canvas
            .image(&img, r.x, r.y, d.profile, d.tone.method, Some(&inside));
    }
}

/// Clear plastic over `c`: one white pixel in two lightens the ink, as
/// a clear case lightens what is behind it (pink over red in the mockup).
fn clear_over(x: i32, y: i32, c: Colour) -> Colour {
    if (x + y) % 2 == 0 { PAPER } else { c }
}

/// The front panel of the insert, flat: the square cover at the top and
/// the band with the artist and the album under it. With art, the cover
/// area stays blank here: the photo goes on after.
fn insert_front(d: &mut Draw, scene: &Scene, ground: Colour) {
    let (fw, fh) = (d.w(), d.h());
    let cover = Rect::new(0, 0, fw as u32, fw as u32);
    if scene.art.is_none() {
        let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
        let plain = if ground == INK { Colour::Red } else { INK };
        d.art_or_title(None, cover, plain, &typeset);
    }
    let band = Rect::new(0, cover.bottom(), fw as u32, (fh - cover.bottom()) as u32);
    d.canvas.fill(band, PAPER);
    d.canvas.fill(Rect::new(0, band.y, band.w, 4), INK);
    // The artist and the album, as on a real insert. With no artist, the
    // band stays blank.
    let bi = (fw as f32 * 0.07) as i32;
    let bw = band.w as i32 - 2 * bi;
    if let Some(artist) = clean(&scene.now.artist) {
        let hf = fit_box(
            display((band.h as f32 * 0.32).min(130.0)),
            &caps(&artist),
            bw as f32,
            band.h as f32 * 0.52,
            2,
            0.9,
            40.0,
        );
        let album = clean(&scene.now.album).map(|a| {
            fit_line(
                Style::new(Font::Bold, (band.h as f32 * 0.14).clamp(30.0, 52.0)),
                &a,
                bw as f32,
                30.0,
            )
        });
        let head_h = text::block_height(&hf, 0.9);
        let total = head_h + album.as_ref().map_or(0.0, |(s, _)| 24.0 + s.cap_height());
        let top = band.y as f32 + (band.h as f32 - total) / 2.0;
        let base = d.lines(&hf, bi, bw, top, 0.9, Align::Left, INK);
        if let Some((s, t)) = album {
            d.line(
                s,
                &t,
                bi,
                bw,
                base + 24.0 + s.cap_height(),
                Align::Left,
                INK,
            );
        }
    }
}

/// The spine panel of the insert, flat: the artist and the album, top to
/// bottom.
fn insert_spine(d: &mut Draw, scene: &Scene) {
    let (sw, sh) = (d.w(), d.h());
    let thick = sw - 20;
    let spine_words: Vec<String> = [clean(&scene.now.artist), clean(&scene.now.album)]
        .into_iter()
        .flatten()
        .map(|s| caps(&s))
        .collect();
    let spine_style = Style::new(Font::Bold, (thick as f32 * 0.78).clamp(28.0, 64.0)).tracked(0.04);
    let spine_len = sh - 70;
    // Both names if they fit at the smallest size, else the artist only.
    let spine_line = match spine_words.as_slice() {
        [] => caps(&scene.now.title),
        [one] => one.clone(),
        all => {
            let both = all.join(" · ");
            if shape(spine_style.with_px(40.0), &both).width <= spine_len as f32 {
                both
            } else {
                all[0].clone()
            }
        }
    };
    d.spine_text(spine_style, &spine_line, 10, 35, spine_len, thick, INK);
}

/// The case in `space`, traced from the approved mockup. First the insert:
/// one folded sheet with a front panel, a spine panel and a back flap. Then
/// the lines of the clear case around it. Returns the panel rect that the
/// case covers.
fn case_view(d: &mut Draw, scene: &Scene, ground: Colour, space: Rect) -> Rect {
    // The corners in the pixels of the mockup (1200 × 896). The case is
    // seen from above, at its front-left corner.
    const BOX: (f32, f32, f32, f32) = (70.0, 67.0, 452.0, 690.0);
    // The case: front (a b c dd), back left (e f), back right (g h).
    const A: (f32, f32) = (132.0, 165.0);
    const B: (f32, f32) = (521.0, 94.0);
    const C: (f32, f32) = (521.0, 673.0);
    const DD: (f32, f32) = (130.0, 757.0);
    const E: (f32, f32) = (72.0, 137.0);
    const F: (f32, f32) = (72.0, 722.0);
    const G: (f32, f32) = (470.0, 67.0);
    const H: (f32, f32) = (470.0, 645.0);
    // The insert: the front panel, the spine panel and the top of the flap.
    const FRONT: [(f32, f32); 4] = [
        (140.0, 180.0),
        (457.0, 123.0),
        (457.0, 663.0),
        (140.0, 732.0),
    ];
    const SPINE: [(f32, f32); 4] = [(82.0, 160.0), (128.0, 180.0), (128.0, 732.0), (82.0, 705.0)];
    // The top edge of the flap is parallel to the back top edge of the case.
    const FLAP: [(f32, f32); 2] = [(427.0, 99.0), (427.0, 128.0)];

    let k = (space.w as f32 / BOX.2).min(space.h as f32 / BOX.3);
    let ox = space.x as f32;
    let oy = space.y as f32 + (space.h as f32 - BOX.3 * k) / 2.0;
    let t = |p: (f32, f32)| (ox + (p.0 - BOX.0) * k, oy + (p.1 - BOX.1) * k);
    let edge = if ground == INK { PAPER } else { INK };

    // The clear plastic: the top, the left side and the front.
    for face in [[E, G, B, A], [E, A, DD, F], [A, B, C, DD]] {
        shapes::polygon(&mut d.canvas, &face.map(t), |x, y| clear_over(x, y, ground));
    }
    // The point of the line a–b at `x`.
    let at =
        |a: (f32, f32), b: (f32, f32), x: f32| (x, a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0));
    let down = |p: (f32, f32), by: f32| (p.0, p.1 + by);
    // The frame lines: one inside the right edge of the front, and one
    // inside the back edge of the left side. The lines of the lid and of
    // the foot stop at them.
    let (fx, lx) = (512.0, 79.0);
    let front_lid = (down(A, 9.0), down(at(A, B, fx), 9.0));
    let front_foot = (down(DD, -10.0), down(at(DD, C, fx), -10.0));
    let side_lid = (down(at(E, A, lx), 9.0), down(A, 9.0));
    let side_foot = (down(at(F, DD, lx), -10.0), down(DD, -10.0));
    // The back edges show through the plastic. At the foot, they end at
    // the corners of the frame lines, as in the mockup.
    for (a, b) in [(G, H), (side_foot.0, H), (H, front_foot.1)] {
        shapes::line(&mut d.canvas, t(a), t(b), (1.5 * k).max(2.0), edge);
    }

    // The insert is one sheet. The flap at the back shows above the front
    // panel, through the top of the case. The fold joins the spine panel
    // to the front panel.
    let sheet = |d: &mut Draw, pts: &[(f32, f32)]| {
        let pts: Vec<(f32, f32)> = pts.iter().map(|p| t(*p)).collect();
        shapes::polygon(&mut d.canvas, &pts, |_, _| PAPER);
    };
    sheet(d, &[SPINE[0], FLAP[0], FLAP[1], FRONT[0]]);
    sheet(d, &[SPINE[0], FRONT[0], SPINE[1]]);
    sheet(d, &[SPINE[1], FRONT[0], FRONT[3], SPINE[2]]);
    // The edge of the flap, and the crease of the fold.
    shapes::line(
        &mut d.canvas,
        t(SPINE[0]),
        t(FLAP[0]),
        (1.2 * k).max(2.0),
        INK,
    );
    shapes::line(
        &mut d.canvas,
        t(FLAP[0]),
        t(FLAP[1]),
        (1.2 * k).max(2.0),
        INK,
    );

    let front_h = (FRONT[3].1 - FRONT[0].1) * k;
    let (fw, fh) = ((front_h * 0.64) as u32, front_h as u32);
    let mut flat = Draw {
        canvas: Canvas::new(fw, fh, PAPER),
        profile: d.profile,
        tone: d.tone,
        portrait: d.portrait,
    };
    insert_front(&mut flat, scene, ground);
    let front = Face::new(FRONT.map(t), fw as f32, fh as f32);
    front.paint(d, &flat.canvas);
    if let Some(art) = scene.art.as_ref() {
        let mut img = fit_image(art, fw, fw, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        front.paint_photo(d, &img);
    }
    let (sw, sh) = ((front_h * 0.12) as u32, front_h as u32);
    let mut flat = Draw {
        canvas: Canvas::new(sw, sh, PAPER),
        profile: d.profile,
        tone: d.tone,
        portrait: d.portrait,
    };
    insert_spine(&mut flat, scene);
    Face::new(SPINE.map(t), sw as f32, sh as f32).paint(d, &flat.canvas);
    // The outline of the sheet.
    let thin = (1.2 * k).max(2.0);
    for q in [FRONT, SPINE] {
        for i in 0..4 {
            shapes::line(&mut d.canvas, t(q[i]), t(q[(i + 1) % 4]), thin, INK);
        }
    }

    // The case lines around the insert. First the outline and the three
    // edges at the near corner.
    let thick = 3.5 * k;
    let fine = (1.5 * k).max(2.0);
    for (a, b) in [(E, G), (G, B), (B, C), (C, DD), (DD, F), (F, E)] {
        shapes::line(&mut d.canvas, t(a), t(b), thick, edge);
    }
    for (a, b) in [(A, B), (A, DD), (A, E)] {
        shapes::line(&mut d.canvas, t(a), t(b), 2.2 * k, edge);
    }
    for (a, b) in [
        front_lid,
        front_foot,
        side_lid,
        side_foot,
        (front_lid.1, front_foot.1),
        (side_lid.0, side_foot.0),
    ] {
        shapes::line(&mut d.canvas, t(a), t(b), fine, edge);
    }
    // The line inside the back edge of the top.
    shapes::line(
        &mut d.canvas,
        t((80.0, 145.0)),
        t((465.0, 76.0)),
        fine,
        edge,
    );
    // Inside the clear strip at the right of the front: the index marks,
    // in pairs, and the line of the tray.
    for y in [197.0, 550.0] {
        for dy in [0.0, 6.5] {
            shapes::line(
                &mut d.canvas,
                t((487.0, y + dy)),
                t((510.0, y + dy + 9.0)),
                fine,
                edge,
            );
        }
    }
    shapes::line(
        &mut d.canvas,
        t((469.0, 490.0)),
        t((511.0, 503.0)),
        fine,
        edge,
    );
    // The light on the lid.
    shapes::line(
        &mut d.canvas,
        t((A.0 + 12.0, A.1 + 3.0)),
        t((B.0 - 30.0, B.1 + 5.5)),
        (1.2 * k).max(2.0),
        PAPER,
    );
    Rect::new(ox as i32, oy as i32, (BOX.2 * k) as u32, (BOX.3 * k) as u32)
}

/// The case stands with its insert to the front, seen from a corner. The
/// tape lies out of it.
pub(crate) fn cassette_case(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Red);
    let fg = text_on(ground);
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let m = 60;
    // Under the case: the service on a stamp, as in the mockup.
    let stamp_h = 100;
    let space = if d.portrait {
        Rect::new(m, m, (w as f32 * 0.46) as u32, (840 - stamp_h) as u32)
    } else {
        Rect::new(m, m, (w as f32 * 0.38) as u32, (h - 2 * m - stamp_h) as u32)
    };
    let case = case_view(d, scene, ground, space);
    let service = caps(&scene.service);
    let (_, service) = fit_line(
        display(40.0).tracked(0.2),
        &service,
        case.w as f32 - 80.0,
        40.0,
    );
    // White for the service and yellow for the state. On a ground of the
    // same ink, the two change places.
    let stamp_fill = |c: Colour| match (c, ground) {
        (Colour::White, Colour::White) => Colour::Yellow,
        (Colour::Yellow, Colour::Yellow) => Colour::White,
        _ => c,
    };
    stamp(
        d,
        &service,
        m,
        case.bottom() + 14,
        Align::Left,
        stamp_fill(PAPER),
        ground,
    );
    let (col, tape_x, tape_w) = if d.portrait {
        let col_x = case.right() + 40;
        (
            Rect::new(col_x, m, (w - m - col_x) as u32, space.h + stamp_h as u32),
            110,
            w - 220,
        )
    } else {
        let col_x = case.right() + 60;
        let tw = w - m - col_x;
        let tape_y = h - m - (tw as f32 * TAPE_SHAPE) as i32;
        (
            Rect::new(col_x, m, tw as u32, (tape_y - 40 - m) as u32),
            col_x,
            tw,
        )
    };

    // The column: the state, then the title, the artist and the next track.
    let st = stamp(
        d,
        state(scene),
        col.right(),
        col.y - 14,
        Align::Right,
        stamp_fill(Colour::Yellow),
        ground,
    );
    let text = Rect::new(
        col.x,
        st.bottom() + 34,
        col.w,
        (col.bottom() - st.bottom() - 34) as u32,
    );
    let max_px = if d.portrait { 120.0 } else { 160.0 };
    TitleBlock::fit(scene, text.w as f32, text.h as f32, max_px).draw(d, text, fg);

    // The tape, out of its case.
    let tape_y = h - m - (tape_w as f32 * TAPE_SHAPE) as i32;
    let label = TapeLabel {
        top: scene.now.title.clone(),
        foot: clean(&scene.now.artist),
        paper: PAPER,
        pen: INK,
        through: if matches!(ground, Colour::Black | Colour::White) {
            Colour::Red
        } else {
            ground
        },
        strip: false,
        accent: None,
        sides: true,
    };
    cassette(d, tape_x, tape_y, tape_w, &label);
}

// -------------------------------------------------------------------- Mixtape

/// A red arrow that points right, with its tip at (`x`, `y`).
fn arrow(d: &mut Draw, x: i32, y: i32, size: i32, c: Colour) {
    let s = size as f32;
    let (x, y) = (x as f32, y as f32);
    shapes::triangle(
        &mut d.canvas,
        [
            (x, y),
            (x - s * 0.5, y - s * 0.36),
            (x - s * 0.5, y + s * 0.36),
        ],
        c,
    );
    d.canvas.fill(
        Rect::new(
            (x - s) as i32,
            (y - s * 0.09) as i32,
            (s * 0.55) as u32,
            (s * 0.18) as u32,
        ),
        c,
    );
}

/// The corners of a `w` × `h` rect with its centre at `c`, turned by
/// `deg` degrees (positive lifts the right side).
pub(crate) fn turned(c: (f32, f32), w: f32, h: f32, deg: f32) -> [(f32, f32); 4] {
    let a = -deg.to_radians();
    let (ca, sa) = (a.cos(), a.sin());
    [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        .map(|(u, v)| (c.0 + u * w * ca - v * h * sa, c.1 + u * w * sa + v * h * ca))
}

/// A flat canvas to draw a part on before it is turned.
pub(crate) fn flat<'a>(d: &Draw<'a>, w: u32, h: u32) -> Draw<'a> {
    Draw {
        canvas: Canvas::new(w.max(1), h.max(1), PAPER),
        profile: d.profile,
        tone: d.tone,
        portrait: d.portrait,
    }
}

/// The state as a round rubber stamp in red, turned a little.
fn round_stamp(d: &mut Draw, text: &str, c: (f32, f32), rad: f32) {
    let side = (rad * 2.0) as u32 + 2;
    let mut f = flat(d, side, side);
    let mid = side as f32 / 2.0;
    f.canvas.ring(mid, mid, rad - 6.0, rad, Colour::Red);
    let words: Vec<&str> = text.split(' ').collect();
    let s = Style::new(Font::Bold, 30.0);
    let step = s.px * 1.0;
    let block = s.cap_height() + step * (words.len() as f32 - 1.0);
    let mut base = mid - block / 2.0 + s.cap_height();
    for word in words {
        f.line(s, word, 0, side as i32, base, Align::Centre, Colour::Red);
        base += step;
    }
    Face::new(
        turned(c, side as f32, side as f32, 12.0),
        side as f32,
        side as f32,
    )
    .paint_only(d, &f.canvas, Colour::Red);
}

/// The service as a solid green stamp with white capitals, turned a
/// little. `c` is its centre.
fn green_stamp(d: &mut Draw, text: &str, c: (f32, f32), max_w: f32) {
    let (s, text) = fit_line(display(40.0).tracked(0.18), text, max_w - 60.0, 40.0);
    let run = shape(s, &text);
    let tw = run.width - s.px * s.tracking;
    let (w, h) = (tw as u32 + 60, s.cap_height() as u32 + 52);
    let mut f = flat(d, w, h);
    f.canvas.fill(Rect::new(0, 0, w, h), Colour::Green);
    f.canvas.outline(Rect::new(8, 8, w - 16, h - 16), 3, PAPER);
    run.draw(
        &mut f.canvas,
        30.0,
        (h as f32 + s.cap_height()) / 2.0,
        PAPER,
    );
    Face::new(turned(c, w as f32, h as f32, 8.0), w as f32, h as f32).paint(d, &f.canvas);
}

/// The mixtape of the approved mockup: the headline, the cover, a tape
/// with a hand-written label behind the insert, the insert as a sheet of
/// ruled paper with the track list, and three lines of text.
pub(crate) fn mixtape(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    // The places come from the mockup (1200 × 896, here × 4/3).
    struct Places {
        frame: Rect,
        head: Rect,
        cover: Rect,
        tape: (i32, i32, i32),
        card: Rect,
        text: (i32, i32, i32),
        text_px: f32,
        text_step: f32,
    }
    let p = if d.portrait {
        Places {
            frame: Rect::new(24, 150, 1152, 1230),
            head: Rect::new(60, 200, 1080, 130),
            cover: Rect::new(60, 380, 520, 520),
            tape: (620, 380, 520),
            card: Rect::new(624, 530, 512, 370),
            text: (60, 965, 1080),
            text_px: 150.0,
            text_step: 126.0,
        }
    } else {
        Places {
            frame: Rect::new(135, 63, 1338, 1090),
            head: Rect::new(213, 100, 1220, 147),
            cover: Rect::new(180, 276, 557, 557),
            tape: (829, 276, 600),
            card: Rect::new(833, 449, 591, 380),
            text: (180, 873, 1240),
            text_px: 104.0,
            text_step: 87.0,
        }
    };
    // The edge of the sheet: a thin line in dark grey.
    shapes::moulded_edge(&mut d.canvas, p.frame, 14.0, 3);

    // The headline: wide capitals. The bold font is drawn flat and then
    // made wider, because Gatefold has no wide font.
    let hs = Style::new(Font::Bold, 200.0);
    let run = shape(hs, "MIXTAPE");
    let (fw, fh) = (run.width.ceil() as u32, hs.cap_height().ceil() as u32);
    let mut f = flat(d, fw, fh);
    run.draw(&mut f.canvas, 0.0, hs.cap_height(), INK);
    let hr = p.head;
    let (x0, y0, x1, y1) = (
        hr.x as f32,
        hr.y as f32,
        hr.right() as f32,
        hr.bottom() as f32,
    );
    Face::new(
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
        fw as f32,
        fh as f32,
    )
    .paint_only(d, &f.canvas, INK);

    // The cover, with a black line around it.
    let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
    d.art_or_title(scene.art.as_ref(), p.cover, INK, &typeset);
    d.canvas.outline(p.cover, 4, INK);

    // The tape, behind the insert: a yellow label with a white strip for
    // the pen. The album is in black and the side is in red.
    let label = TapeLabel {
        top: clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone()),
        foot: None,
        paper: Colour::Yellow,
        pen: INK,
        through: Colour::Red,
        strip: true,
        accent: Some("SIDE A".into()),
        sides: false,
    };
    cassette(d, p.tape.0, p.tape.1, p.tape.2, &label);

    // The insert: ruled paper with a red margin. The tape shows only
    // above it.
    let card = p.card;
    let tape_h = (p.tape.2 as f32 * TAPE_SHAPE) as i32;
    d.canvas.fill(
        Rect::new(
            p.tape.0 - 12,
            card.y,
            p.tape.2 as u32 + 24,
            (p.tape.1 + tape_h + 4 - card.y).max(0) as u32,
        ),
        PAPER,
    );
    d.canvas.fill(card, PAPER);
    let pitch = (card.h as f32 / 9.75).round() as i32;
    let first = card.y + (pitch as f32 * 1.33) as i32;
    let mut ry = first;
    while ry < card.bottom() - 10 {
        d.canvas
            .fill(Rect::new(card.x, ry, card.w, 2), Colour::Blue);
        ry += pitch;
    }
    let margin = card.x + (card.w as f32 * 0.215) as i32;
    d.canvas
        .fill(Rect::new(margin, card.y, 3, card.h), Colour::Red);
    d.canvas.outline(card, 4, INK);

    // The tracks sit on the rules: this one, the next and the one after.
    let tracks: [Option<&Track>; 3] = [Some(&scene.now), scene.next.as_ref(), scene.then.as_ref()];
    let title = Style::new(Font::Bold, pitch as f32 * 1.2);
    let tx = margin + 18;
    for (i, t) in tracks.iter().enumerate() {
        let Some(t) = t else { continue };
        let base = (first + (2 + 2 * i as i32) * pitch) as f32 - 4.0;
        d.line(
            title,
            &(i + 1).to_string(),
            card.x,
            margin - 12 - card.x,
            base,
            Align::Right,
            INK,
        );
        // The first row stops before the round stamp.
        let right = card.right() - if i == 0 { 112 } else { 24 };
        let (s, line) = fit_line(title, &t.title, (right - tx) as f32, 30.0);
        d.line(s, &line, tx, right - tx, base, Align::Left, INK);
        if i == 0 {
            let num_w = shape(title, "1").width as i32;
            arrow(
                d,
                margin - 12 - num_w - 14,
                (base - title.cap_height() / 2.0) as i32,
                (pitch as f32 * 1.6) as i32,
                Colour::Red,
            );
        }
    }
    // The state on a round stamp at the top right of the insert, and the
    // service on a green stamp at its bottom right.
    round_stamp(
        d,
        state(scene),
        ((card.right() - 44) as f32, (card.y + 34) as f32),
        88.0,
    );
    green_stamp(
        d,
        &caps(&scene.service),
        ((card.right() - 72) as f32, (card.bottom() - 18) as f32),
        card.w as f32 * 0.8,
    );

    // Under the cover: the title, who it is by and the album, in three
    // lines of one size.
    let (tx, top, tw) = p.text;
    let lines = [
        Some(caps(&scene.now.title)),
        clean(&scene.now.artist).map(|a| format!("BY {}", caps(&a))),
        clean(&scene.now.album).map(|a| caps(&a)),
    ];
    let style = display(p.text_px);
    let mut base = top as f32 + style.cap_height();
    for line in lines.into_iter().flatten() {
        let (s, t) = fit_line(style, &line, tw as f32, 44.0);
        d.line(s, &t, tx, tw, base, Align::Left, INK);
        base += p.text_step;
    }
}

// ------------------------------------------------------------------ Tape deck

/// A transport key.
#[derive(Clone, Copy, PartialEq)]
enum Key {
    Rewind,
    Play,
    Pause,
    Forward,
    Stop,
}

impl Key {
    fn label(self) -> &'static str {
        match self {
            Key::Rewind => "REWIND",
            Key::Play => "PLAY",
            Key::Pause => "PAUSE",
            Key::Forward => "FORWARD",
            Key::Stop => "STOP",
        }
    }
}

/// The symbol of a key, centred in `r`.
fn key_symbol(d: &mut Draw, k: Key, r: Rect, c: Colour) {
    let cx = r.x as f32 + r.w as f32 / 2.0;
    let cy = r.y as f32 + r.h as f32 / 2.0;
    let s = (r.h as f32 * 0.4).min(r.w as f32 * 0.28);
    let tri = |d: &mut Draw, x: f32, right: bool| {
        let (tip, back) = if right {
            (x + s * 0.5, x - s * 0.5)
        } else {
            (x - s * 0.5, x + s * 0.5)
        };
        shapes::triangle(
            &mut d.canvas,
            [(tip, cy), (back, cy - s * 0.55), (back, cy + s * 0.55)],
            c,
        );
    };
    match k {
        Key::Play => tri(d, cx + s * 0.1, true),
        Key::Rewind => {
            tri(d, cx - s * 0.45, false);
            tri(d, cx + s * 0.45, false);
        }
        Key::Forward => {
            tri(d, cx - s * 0.45, true);
            tri(d, cx + s * 0.45, true);
        }
        Key::Pause => {
            for dx in [-0.42, 0.18] {
                d.canvas.fill(
                    Rect::new(
                        (cx + s * dx) as i32,
                        (cy - s * 0.55) as i32,
                        (s * 0.24) as u32,
                        (s * 1.1) as u32,
                    ),
                    c,
                );
            }
        }
        Key::Stop => {
            let q = (s * 0.95) as i32;
            d.canvas.fill(
                Rect::new(cx as i32 - q / 2, cy as i32 - q / 2, q as u32, q as u32),
                c,
            );
        }
    }
}

/// The front of the deck in `r`, traced from the approved mockup: an
/// outline on the ground, a glass door with the tape behind it, and the
/// transport keys with their names. The key that is down tells the state.
fn deck(d: &mut Draw, scene: &Scene, r: Rect, ground: Colour) {
    let edge = if ground == INK { PAPER } else { INK };
    let fg = text_on(ground);
    // One unit: a pixel of the mockup deck at its traced size.
    let u = r.w as f32 / 717.0;
    let at = |x: f32, y: f32| (r.x + (x * u) as i32, r.y + (y * u) as i32);
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        let (px, py) = at(x, y);
        Rect::new(px, py, (w * u) as u32, (h * u) as u32)
    };
    shapes::round_ring(&mut d.canvas, r, 14.0 * u, 4, edge);
    let (_, div_y) = at(0.0, 296.0);
    d.canvas.fill(Rect::new(r.x, div_y, r.w, 4), edge);

    // The door: glass over the ground, with the light on it.
    let door = rect(35.0, 24.0, 652.0, 248.0);
    let rad = 12.0 * u;
    for y in door.y..door.bottom() {
        for x in door.x..door.right() {
            if !shapes::in_round_rect(x, y, door, rad) {
                continue;
            }
            // Bands of light go up to the right.
            let t = ((x - door.x) as f32 + (y - door.y) as f32 * 0.75) / u;
            let band = t.rem_euclid(150.0);
            let lit = (20.0..34.0).contains(&band) || (62.0..92.0).contains(&band);
            d.canvas
                .set(x, y, if lit { PAPER } else { clear_over(x, y, ground) });
        }
    }
    shapes::round_ring(&mut d.canvas, door, rad, 4, edge);
    // The label of the tape: the title and the artist over a thin rule.
    let strip = rect(53.0, 40.0, 614.0, 66.0);
    shapes::round_rect(&mut d.canvas, strip, 6.0 * u, PAPER);
    let line = match clean(&scene.now.artist) {
        Some(a) => format!("{} · {a}", caps(&scene.now.title)),
        None => caps(&scene.now.title),
    };
    let (s, line) = fit_line(
        Style::new(Font::Bold, (30.0 * u).max(28.0)),
        &line,
        strip.w as f32 - 40.0 * u,
        28.0,
    );
    let base = strip.y as f32 + (strip.h as f32 + s.cap_height()) / 2.0 - 4.0 * u;
    d.line(s, &line, strip.x, strip.w as i32, base, Align::Centre, INK);
    let rule_w = (shape(s, &line).width + 80.0 * u).min(strip.w as f32 - 20.0);
    d.canvas.fill(
        Rect::new(
            strip.x + ((strip.w as f32 - rule_w) / 2.0) as i32,
            (base + 10.0 * u) as i32,
            rule_w as u32,
            2,
        ),
        INK,
    );
    // The tape: a black body, two red reels and the light between the
    // two packs.
    let body = rect(123.0, 118.0, 461.0, 88.0);
    let (lx, cy) = at(209.0, 162.0);
    let (rx, _) = at(467.0, 162.0);
    let reels = [lx as f32, rx as f32];
    let cyf = cy as f32;
    let pack = (rx - lx) as f32 / 2.0 - 14.0 * u;
    let mid = (lx + rx) as f32 / 2.0;
    for y in body.y..body.bottom() {
        for x in body.x..body.right() {
            if !shapes::in_round_rect(x, y, body, 10.0 * u) {
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let on_pack = reels.iter().any(|&hx| {
                let (dx, dy) = (px - hx, py - cyf);
                dx * dx + dy * dy <= pack * pack
            });
            let gap = !on_pack && (px - mid).abs() < 40.0 * u;
            d.canvas.set(x, y, if gap { PAPER } else { INK });
        }
    }
    for hx in reels {
        d.canvas.disc(hx, cyf, 40.0 * u, Colour::Red);
        d.canvas.ring(hx, cyf, 25.0 * u, 31.0 * u, INK);
        d.canvas.disc(hx, cyf, 20.0 * u, PAPER);
        d.canvas.disc(hx, cyf, 8.0 * u, INK);
        for k in 0..6 {
            let a = k as f32 * TAU / 6.0;
            d.canvas.disc(
                hx + a.cos() * 14.5 * u,
                cyf + a.sin() * 14.5 * u,
                3.2 * u,
                INK,
            );
        }
    }

    // The keys, with their names over them. A key that is down is green
    // (yellow for PAUSE).
    let keys = [Key::Rewind, Key::Play, Key::Pause, Key::Forward, Key::Stop];
    let down = if scene.paused { Key::Pause } else { Key::Play };
    let lamp = if scene.paused {
        Colour::Yellow
    } else {
        Colour::Green
    };
    let name = display((28.0 * u).max(28.0)).tracked(0.04);
    let (kw, kh, pitch) = (112.0, 84.0, 131.0);
    for (i, &k) in keys.iter().enumerate() {
        let kx = 38.0 + i as f32 * pitch;
        let (nx, ny) = at(kx, 310.0);
        d.line(
            name,
            k.label(),
            nx,
            (kw * u) as i32,
            ny as f32 + name.cap_height(),
            Align::Centre,
            fg,
        );
        let key = rect(kx, 346.0, kw, kh);
        if k == down {
            shapes::round_rect(&mut d.canvas, key, 12.0 * u, INK);
            shapes::round_rect(&mut d.canvas, key.grow(-5), 9.0 * u, lamp);
            shapes::round_ring(&mut d.canvas, key.grow(-12), 6.0 * u, 3, INK);
            key_symbol(d, k, key, INK);
        } else {
            shapes::round_rect(&mut d.canvas, key, 12.0 * u, INK);
            shapes::round_ring(&mut d.canvas, key.grow(-7), 8.0 * u, 3, PAPER);
            key_symbol(d, k, key, PAPER);
        }
    }
}

/// The service as an outlined rubber stamp, turned a little. `c` is its
/// centre.
fn outline_stamp(d: &mut Draw, text: &str, c: (f32, f32), ink: Colour, max_w: f32) {
    let (s, text) = fit_line(display(44.0).tracked(0.14), text, max_w - 60.0, 40.0);
    let run = shape(s, &text);
    let tw = run.width - s.px * s.tracking;
    let (w, h) = (tw as u32 + 56, s.cap_height() as u32 + 48);
    let mut f = flat(d, w, h);
    f.canvas.outline(Rect::new(0, 0, w, h), 6, INK);
    f.canvas.outline(Rect::new(10, 10, w - 20, h - 20), 2, INK);
    run.draw(&mut f.canvas, 28.0, (h as f32 + s.cap_height()) / 2.0, INK);
    let face = Face::new(turned(c, w as f32, h as f32, 10.0), w as f32, h as f32);
    let r = face.bounds();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if let Some((fu, fv)) = face.uv(x, y)
                && f.canvas.get(fu as i32, fv as i32) == Some(INK.code())
            {
                d.canvas.set(x, y, ink);
            }
        }
    }
}

/// The tape deck of the approved mockup: the cover with the state on a
/// tab, the title and the credits, the front of a deck with the tape
/// behind its glass door, and the service on a stamp.
pub(crate) fn tape_deck(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Blue);
    let fg = text_on(ground);
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    // The places come from the mockup (1200 × 896, here × 4/3).
    let (cover, text, deck_r, stamp_c) = if d.portrait {
        (
            Rect::new(60, 120, 520, 520),
            Rect::new(620, 130, 520, 510),
            Rect::new(60, 740, 1080, 687),
            (990.0, 1512.0),
        )
    } else {
        (
            Rect::new(80, 153, 667, 667),
            Rect::new(800, 160, 720, 380),
            Rect::new(800, 571, 717, 456),
            (1440.0, 1112.0),
        )
    };

    // The state on a tab at the top left of the cover.
    let tab_ink = if ground == Colour::Red {
        Colour::Yellow
    } else {
        Colour::Red
    };
    let s = small();
    let st = state(scene);
    let tw = (shape(s, st).width - s.px * s.tracking) as i32 + 36;
    let tab = Rect::new(cover.x, cover.y - 50, tw as u32, 62);
    shapes::round_rect(&mut d.canvas, tab, 10.0, tab_ink);
    d.line(
        s,
        st,
        tab.x + 18,
        tw,
        tab.y as f32 + (50.0 + s.cap_height()) / 2.0,
        Align::Left,
        INK,
    );
    let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
    let plain = if ground == INK { Colour::Red } else { INK };
    d.art_or_title(scene.art.as_ref(), cover, plain, &typeset);
    d.canvas.outline(cover, 5, INK);

    // The title, then the artist, the album and the next track.
    let lines: [(Option<String>, Style, f32); 3] = [
        (clean(&scene.now.artist), Style::new(Font::Bold, 70.0), 34.0),
        (
            clean(&scene.now.album).map(|a| caps(&a)),
            display(74.0),
            24.0,
        ),
        (
            scene
                .next
                .as_ref()
                .map(|n| format!("NEXT TRACK: {}", caps(&n.title))),
            display(60.0),
            46.0,
        ),
    ];
    let under: f32 = lines
        .iter()
        .filter(|l| l.0.is_some())
        .map(|l| l.2 + l.1.cap_height())
        .sum();
    let tf = fit_box(
        display(if d.portrait { 120.0 } else { 132.0 }),
        &caps(&scene.now.title),
        text.w as f32,
        text.h as f32 - under,
        if d.portrait { 4 } else { 2 },
        0.9,
        52.0,
    );
    let mut base = d.lines(
        &tf,
        text.x,
        text.w as i32,
        text.y as f32,
        0.9,
        Align::Left,
        fg,
    );
    for (line, style, gap) in lines {
        let Some(line) = line else { continue };
        let (s, t) = fit_line(style, &line, text.w as f32, 34.0);
        base += gap + style.cap_height();
        d.line(s, &t, text.x, text.w as i32, base, Align::Left, fg);
    }

    deck(d, scene, deck_r, ground);
    outline_stamp(d, &caps(&scene.service), stamp_c, fg, 420.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nowplaying::Media;

    fn scene(title: &str, artist: &str, next: Option<&str>) -> Scene {
        let track = |t: &str, a: Option<&str>| Track {
            title: t.into(),
            artist: a.map(str::to_string),
            album: None,
        };
        Scene {
            now: track(title, Some(artist)),
            next: next.map(|n| track(n, None)),
            then: None,
            art: None,
            service: "Navidrome".into(),
            paused: true,
            media: Media::Music,
        }
    }

    const TITLES: [&str; 6] = [
        "Low",
        "One Two Three Four Five Six Seven Eight Nine",
        "Harbour Lights",
        "Love Will Tear Us Apart Again",
        "One Two Three Four Five Six",
        "The Night We Drove All the Way to the Coast and Back Again and Then Did It Again",
    ];
    const ARTISTS: [&str; 3] = [
        "Lankum",
        "The Mary Wallopers, Lankum, Radie Peat, John Francis Flynn",
        "Orla and the Late Ferries with the Quiet Weather Orchestra and Marlow Fen and Friends",
    ];

    #[test]
    fn the_title_block_of_cassette_stays_above_the_tape() {
        // The columns of the 13.3" panel: 812 × 402 in landscape and
        // 556 × 728 in portrait. In landscape, the block was higher than
        // the column by 46 px at most: a title of two lines at the full
        // size with an artist of two lines.
        for (w, h, max_px) in [
            (812.0, 402.0, 160.0),
            (556.0, 728.0, 120.0),
            (700.0, 340.0, 160.0),
        ] {
            for title in TITLES {
                for artist in ARTISTS {
                    for next in [None, Some("Building Up and Tearing England Down")] {
                        let b = TitleBlock::fit(&scene(title, artist, next), w, h, max_px);
                        assert!(
                            b.height() <= h,
                            "{w} × {h}: {title} / {artist}: {} px",
                            b.height()
                        );
                        for line in &b.title.lines {
                            assert!(text::width(b.title.style, line) <= w);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_track_of_the_owner_shows_its_next_track_above_the_tape() {
        // The owner saw this track on the 13.3" panel in landscape: the
        // tape hid the lower half of NEXT. The title has two lines at the
        // full size, and the artist has two lines.
        let (w, h, max_px) = (812.0, 402.0, 160.0);
        let s = scene(
            "Frost Is All Over",
            "The Mary Wallopers, Radie Peat",
            Some("Crowns Of England"),
        );
        // The rule before the fix: an artist of two lines at the full
        // size, and no limit for the height. The block is then higher
        // than the column.
        let mut before = TitleBlock::fit(&s, w, h, max_px);
        before.artist = Some(fit_box(
            Style::new(Font::Bold, 66.0),
            "The Mary Wallopers, Radie Peat",
            w,
            150.0,
            2,
            1.05,
            34.0,
        ));
        assert_eq!(before.artist.as_ref().map(|a| a.lines.len()), Some(2));
        assert!(before.height() > h + 40.0, "{} px", before.height());

        // Now the artist is on one line, not much smaller, and the title
        // keeps its size.
        let b = TitleBlock::fit(&s, w, h, max_px);
        assert!(b.height() <= h, "{} px", b.height());
        assert_eq!(b.title.lines, ["FROST IS ALL", "OVER"]);
        assert_eq!(b.title.style.px, before.title.style.px);
        let artist = b.artist.as_ref().expect("an artist");
        assert_eq!(artist.lines, ["The Mary Wallopers, Radie Peat"]);
        assert!(artist.style.px >= 66.0 * TitleBlock::ARTIST_ONE_LINE);
        assert_eq!(
            b.next.as_ref().map(|n| n.1.as_str()),
            Some("NEXT · Crowns Of England")
        );
    }

    #[test]
    fn a_track_that_fitted_keeps_its_artist_of_two_lines() {
        // The block of this track is not higher than the column. One
        // line for the artist does not make the title larger, thus the
        // artist keeps its two lines at the full size.
        let s = scene("Low", "The Mary Wallopers, Radie Peat", Some("Low Tide"));
        let b = TitleBlock::fit(&s, 812.0, 402.0, 160.0);
        let artist = b.artist.as_ref().expect("an artist");
        assert_eq!(artist.lines.len(), 2);
        assert_eq!(artist.style.px, 66.0);
        assert!(b.height() <= 402.0);
    }

    #[test]
    fn a_title_that_is_too_long_keeps_the_artist_and_the_next_track() {
        // No step can show this title. The smaller steps would only
        // remove the second artist line and the next track.
        let title = "The Night We Drove All the Way to the Coast and Back Again \
            and Then Did It All Over Again the Next Night and the Night \
            After That Until the Summer Was Over and the Ferries Stopped";
        for (w, h, max_px) in [(812.0, 402.0, 160.0), (556.0, 728.0, 120.0)] {
            let s = scene(title, ARTISTS[1], Some("Low Tide"));
            let b = TitleBlock::fit(&s, w, h, max_px);
            assert!(b.title.lines.last().unwrap().ends_with('…'));
            assert_eq!(b.artist.as_ref().map(|a| a.lines.len()), Some(2));
            assert!(b.next.is_some());
            assert!(b.height() <= h);
        }
    }

    #[test]
    fn a_usual_track_keeps_the_large_title_and_the_next_track() {
        let s = scene("Harbour Lights", "The Quiet Weather", Some("Low Tide"));
        let b = TitleBlock::fit(&s, 812.0, 402.0, 160.0);
        // The title has the size of the rule with no limit: 62 % of the
        // height.
        let free = fit_box(
            display(160.0),
            "HARBOUR LIGHTS",
            812.0,
            402.0 * 0.62,
            3,
            0.9,
            56.0,
        );
        assert_eq!(b.title.style.px, free.style.px);
        assert!(b.next.is_some());
        assert_eq!(b.artist.as_ref().map(|a| a.lines.len()), Some(1));
    }
}

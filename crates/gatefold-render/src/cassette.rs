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
use crate::shapes::{self, in_round_rect, moulding};
use crate::text::{self, Font, Style, caps, fit_box, fit_line, shape};
use crate::{Fit, fit as fit_image, tone};
use image::RgbImage;

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// The shape of a compact cassette: height ÷ width.
const TAPE_SHAPE: f32 = 0.635;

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
}

/// Stadium: a rect with half-circle ends.
fn in_stadium(x: i32, y: i32, r: Rect) -> bool {
    in_round_rect(x, y, r, r.h as f32 / 2.0)
}

/// A compact cassette, label side up, `w` px wide at (`x`, `y`). Returns
/// its rect.
pub(crate) fn cassette(d: &mut Draw, x: i32, y: i32, w: i32, label: &TapeLabel) -> Rect {
    let wf = w as f32;
    let h = (wf * TAPE_SHAPE) as i32;
    let hf = h as f32;
    let px = |f: f32| x + (wf * f) as i32;
    let py = |f: f32| y + (hf * f) as i32;
    let r = Rect::new(x, y, w as u32, h as u32);
    let c = &mut d.canvas;

    // The shell, with a dark grey rim so that it shows on a black ground.
    shapes::round_rect(c, r, wf * 0.03, INK);
    shapes::moulded_edge(c, r, wf * 0.03, 5);

    // The label.
    let lab = Rect::new(px(0.06), py(0.06), (wf * 0.88) as u32, (hf * 0.66) as u32);
    shapes::round_rect(c, lab, wf * 0.012, label.paper);

    // The opening in the label, and the clear window in it.
    let opening = Rect::new(px(0.2), py(0.31), (wf * 0.6) as u32, (hf * 0.26) as u32);
    let window = opening.grow(-(hf * 0.025) as i32);
    let hub_y = (opening.y as f32 + opening.h as f32 / 2.0) as i32;
    let hubs = [(px(0.29), hub_y), (px(0.71), hub_y)];
    // The tape packs: the left is fuller, as at the start of a side.
    let packs = [wf * 0.15, wf * 0.085];
    for yy in opening.y..opening.bottom() {
        for xx in opening.x..opening.right() {
            if !in_stadium(xx, yy, opening) {
                continue;
            }
            if !in_stadium(xx, yy, window) {
                c.set(xx, yy, INK);
                continue;
            }
            let on_pack = hubs.iter().zip(packs).any(|(&(hx, hy), pr)| {
                let (dx, dy) = ((xx - hx) as f32, (yy - hy) as f32);
                dx * dx + dy * dy <= pr * pr
            });
            c.set(xx, yy, if on_pack { INK } else { moulding(xx, yy) });
        }
    }
    // The hubs: white rings with six teeth.
    for (hx, hy) in hubs {
        let (hx, hy) = (hx as f32, hy as f32);
        c.disc(hx, hy, wf * 0.042, PAPER);
        c.disc(hx, hy, wf * 0.03, INK);
        for k in 0..6 {
            let a = k as f32 * TAU / 6.0;
            c.disc(
                hx + a.cos() * wf * 0.026,
                hy + a.sin() * wf * 0.026,
                wf * 0.0075,
                PAPER,
            );
        }
    }

    // The bottom of the shell: a raised trapezoid with the holes for the
    // capstans and the guides.
    let (ty0, ty1) = (hf * 0.8, hf - 6.0);
    let in_trap = |xx: i32, yy: i32, inset: f32| {
        let (fx, fy) = (xx as f32 - x as f32 + 0.5, yy as f32 - y as f32 + 0.5);
        if fy < ty0 + inset || fy > ty1 {
            return false;
        }
        let t = (fy - ty0) / (ty1 - ty0);
        let half = wf * (0.27 + 0.07 * t) - inset;
        (fx - wf / 2.0).abs() <= half
    };
    for yy in py(0.79)..(y + h) {
        for xx in px(0.15)..px(0.85) {
            if in_trap(xx, yy, 0.0) && !in_trap(xx, yy, 5.0) {
                c.set(xx, yy, moulding(xx, yy));
            }
        }
    }
    let hole_y = hf * 0.905 + y as f32;
    for s in [-1.0, 1.0] {
        c.disc(x as f32 + wf * (0.5 + s * 0.2), hole_y, wf * 0.02, PAPER);
        let sq = (wf * 0.026) as i32;
        c.fill(
            Rect::new(
                (x as f32 + wf * (0.5 + s * 0.09)) as i32 - sq / 2,
                hole_y as i32 - sq / 2,
                sq as u32,
                sq as u32,
            ),
            PAPER,
        );
    }
    // Three screws.
    for (sx, sy) in [(0.05, 0.9), (0.95, 0.9), (0.5, 0.76)] {
        let (cx, cy) = (x as f32 + wf * sx, y as f32 + hf * sy);
        let rad = wf * 0.016;
        c.disc(cx, cy, rad, PAPER);
        let t = (rad * 0.3).max(3.0) as u32;
        c.fill(
            Rect::new(
                (cx - rad * 0.7) as i32,
                cy as i32 - t as i32 / 2,
                (rad * 1.4) as u32,
                t,
            ),
            INK,
        );
    }

    // The text on the label.
    let inset = (wf * 0.045) as i32;
    let top = Rect::new(
        lab.x + inset,
        py(0.085),
        lab.w - 2 * inset as u32,
        (hf * 0.2) as u32,
    );
    let f = fit_box(
        display((hf * 0.2).min(110.0)),
        &caps(&label.top),
        top.w as f32,
        top.h as f32,
        2,
        0.9,
        30.0,
    );
    d.lines(
        &f,
        top.x,
        top.w as i32,
        top.y as f32,
        0.9,
        Align::Left,
        label.pen,
    );
    // The side, at the left of the window, and the length at the right.
    let side = display((hf * 0.17).clamp(40.0, 120.0));
    let side_base = hub_y as f32 + side.cap_height() / 2.0;
    let left = Rect::new(lab.x, 0, (opening.x - lab.x) as u32, 0);
    d.line(
        side,
        "A",
        left.x,
        left.w as i32,
        side_base,
        Align::Centre,
        label.pen,
    );
    let len = Style::new(Font::Bold, (hf * 0.075).max(28.0));
    let right_x = opening.right();
    d.line(
        len,
        "C90",
        right_x,
        lab.right() - right_x,
        hub_y as f32 + len.cap_height() / 2.0,
        Align::Centre,
        label.pen,
    );
    if let Some(foot) = &label.foot {
        let zone_top = opening.bottom() as f32;
        let zone = lab.bottom() as f32 - zone_top;
        let (s, t) = fit_line(
            Style::new(Font::Bold, (zone * 0.55).clamp(28.0, 48.0)),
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
            Align::Left,
            label.pen,
        );
    }
    r
}

/// Small tracked capitals in a box: a sticker or a stamp. `x` is the left
/// edge, or the right edge for `Align::Right`. Returns the box.
fn sticker(
    d: &mut Draw,
    text: &str,
    x: i32,
    y: i32,
    a: Align,
    fg: Colour,
    fill: Option<Colour>,
) -> Rect {
    let s = small();
    let run = shape(s, text);
    let pad = 18;
    let w = run.width as i32 + 2 * pad;
    let h = (s.cap_height() + 2.0 * 17.0) as i32;
    let left = if a == Align::Right { x - w } else { x };
    let r = Rect::new(left, y, w as u32, h as u32);
    if let Some(f) = fill {
        d.canvas.fill(r, f);
    }
    d.canvas.outline(r, 4, fg);
    run.draw(
        &mut d.canvas,
        (left + pad) as f32,
        y as f32 + (h as f32 + s.cap_height()) / 2.0,
        fg,
    );
    r
}

/// The title, the artist and the next track, from `top`, in a column.
/// Returns the bottom of the text.
fn title_block(d: &mut Draw, scene: &Scene, col: Rect, max_px: f32, fg: Colour) -> f32 {
    let tf = fit_box(
        display(max_px),
        &caps(&scene.now.title),
        col.w as f32,
        col.h as f32 * 0.62,
        3,
        0.9,
        56.0,
    );
    let mut base = d.lines(&tf, col.x, col.w as i32, col.y as f32, 0.9, Align::Left, fg);
    if let Some(artist) = clean(&scene.now.artist) {
        let af = fit_box(
            Style::new(Font::Bold, (max_px * 0.42).clamp(34.0, 66.0)),
            &artist,
            col.w as f32,
            150.0,
            2,
            1.05,
            34.0,
        );
        base = d.lines(&af, col.x, col.w as i32, base + 34.0, 1.05, Align::Left, fg);
    }
    if let Some(next) = &scene.next {
        let (s, t) = fit_line(
            Style::new(Font::Bold, 38.0),
            &format!("NEXT · {}", next.title),
            col.w as f32,
            30.0,
        );
        base += 30.0 + s.cap_height();
        d.line(s, &t, col.x, col.w as i32, base, Align::Left, fg);
    }
    base
}

// ----------------------------------------------------------- Cassette and case

/// The view of the case, traced from the approved mockup: the front keeps
/// its shape with a small tilt (its top edge rises 0.08 to the right), and
/// the depth goes back up to the right at 45°. In case units: x is along
/// the front, y is up and z goes back.
struct View {
    ox: f32,
    oy: f32,
    s: f32,
}

impl View {
    /// One unit along x, and along z, on the panel (y is straight up).
    const EX: (f32, f32) = (1.0, -0.08);
    const EZ: (f32, f32) = (0.707, -0.707);

    fn new() -> Self {
        Self {
            ox: 0.0,
            oy: 0.0,
            s: 1.0,
        }
    }

    /// The point on the panel.
    fn p(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let sx = x * Self::EX.0 + z * Self::EZ.0;
        let sy = x * Self::EX.1 - y + z * Self::EZ.1;
        (self.ox + self.s * sx, self.oy + self.s * sy)
    }
}

/// A flat picture laid on a face: pixel (u, v) of the picture is at
/// `o + u·a + v·b` on the panel.
struct Face {
    o: (f32, f32),
    a: (f32, f32),
    b: (f32, f32),
    w: f32,
    h: f32,
}

impl Face {
    /// A face whose picture starts at `corner` and runs along `du` (one
    /// pixel of the picture) and `dv`, in case units.
    fn new(v: &View, corner: [f32; 3], du: [f32; 3], dv: [f32; 3], w: f32, h: f32) -> Self {
        let o = v.p(corner[0], corner[1], corner[2]);
        let pa = v.p(corner[0] + du[0], corner[1] + du[1], corner[2] + du[2]);
        let pb = v.p(corner[0] + dv[0], corner[1] + dv[1], corner[2] + dv[2]);
        Self {
            o,
            a: (pa.0 - o.0, pa.1 - o.1),
            b: (pb.0 - o.0, pb.1 - o.1),
            w,
            h,
        }
    }

    /// The picture pixel under the centre of panel pixel (x, y), if any.
    fn uv(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        let (px, py) = (x as f32 + 0.5 - self.o.0, y as f32 + 0.5 - self.o.1);
        let det = self.a.0 * self.b.1 - self.a.1 * self.b.0;
        let u = (px * self.b.1 - py * self.b.0) / det;
        let v = (self.a.0 * py - self.a.1 * px) / det;
        (u >= 0.0 && v >= 0.0 && u < self.w && v < self.h).then_some((u, v))
    }

    /// The panel pixels that can be on the face.
    fn bounds(&self) -> Rect {
        let pts = [
            self.o,
            (self.o.0 + self.a.0 * self.w, self.o.1 + self.a.1 * self.w),
            (self.o.0 + self.b.0 * self.h, self.o.1 + self.b.1 * self.h),
            (
                self.o.0 + self.a.0 * self.w + self.b.0 * self.h,
                self.o.1 + self.a.1 * self.w + self.b.1 * self.h,
            ),
        ];
        let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32;
        let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
        let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        Rect::new(x0, y0, (x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32)
    }

    /// Copy a flat drawing onto the face.
    fn paint(&self, d: &mut Draw, flat: &Canvas) {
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

    /// Lay a photo on the part of the face from (`left`, `top`) (in picture pixels)
    /// with the photo's own height, then dither it there. The photo is
    /// turned before the dither, so that the dither pattern stays even.
    fn paint_photo(&self, d: &mut Draw, photo: &RgbImage, left: f32, top: f32) {
        let r = self.bounds();
        let mut img = RgbImage::new(r.w.max(1), r.h.max(1));
        let ph = photo.height() as f32;
        for y in 0..r.h as i32 {
            for x in 0..r.w as i32 {
                if let Some((u, v)) = self.uv(r.x + x, r.y + y) {
                    let (sx, sy) = ((u - left).max(0.0) as u32, (v - top).max(0.0) as u32);
                    if u >= left && (v - top) < ph && sx < photo.width() {
                        img.put_pixel(
                            x as u32,
                            y as u32,
                            *photo.get_pixel(sx, sy.min(photo.height() - 1)),
                        );
                    }
                }
            }
        }
        let inside = |x: i32, y: i32| {
            self.uv(x, y)
                .is_some_and(|(u, v)| u >= left && v >= top && v - top < ph)
        };
        d.canvas
            .image(&img, r.x, r.y, d.profile, d.tone.method, Some(&inside));
    }
}

/// Clear plastic over `c`: one white pixel in four lightens the ink, as
/// a clear case lightens what is behind it.
fn clear_over(x: i32, y: i32, c: Colour) -> Colour {
    if x % 2 == 0 && y % 2 == 0 { PAPER } else { c }
}

/// The front of the insert, flat: the spine at the left, as in the mockup,
/// then the square cover at the top and the band with the artist and the
/// album under it. With art, the cover area stays
/// blank here: the photo goes on after. Returns the left of the cover.
fn insert_front(d: &mut Draw, scene: &Scene, ground: Colour) -> i32 {
    let (iw, ih) = (d.w(), d.h());
    let sw = (iw as f32 * 0.15) as i32;
    let mut spine = Draw {
        canvas: Canvas::new(sw as u32, ih as u32, PAPER),
        profile: d.profile,
        tone: d.tone,
        portrait: d.portrait,
    };
    insert_spine(&mut spine, scene);
    for y in 0..ih {
        for x in 0..sw {
            if let Some(c) = spine.canvas.get(x, y).and_then(Colour::from_code) {
                d.canvas.set(x, y, c);
            }
        }
    }
    d.canvas.fill(Rect::new(sw, 0, 4, ih as u32), INK);
    let left = sw + 4;
    let fw = iw - left;
    let cover = Rect::new(left, 0, fw as u32, fw as u32);
    if scene.art.is_none() {
        let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
        let plain = if ground == INK { Colour::Red } else { INK };
        d.art_or_title(None, cover, plain, &typeset);
    }
    let band = Rect::new(
        left,
        cover.bottom(),
        fw as u32,
        (ih - cover.bottom()) as u32,
    );
    d.canvas.fill(band, PAPER);
    d.canvas.fill(Rect::new(left, band.y, band.w, 4), INK);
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
        let base = d.lines(&hf, left + bi, bw, top, 0.9, Align::Left, INK);
        if let Some((s, t)) = album {
            d.line(
                s,
                &t,
                left + bi,
                bw,
                base + 24.0 + s.cap_height(),
                Align::Left,
                INK,
            );
        }
    }
    left
}

/// The spine of the insert, flat: the artist and the album, top to
/// bottom.
fn insert_spine(d: &mut Draw, scene: &Scene) {
    let (sw, sh) = (d.w(), d.h());
    let thick = sw - 20;
    let spine_words: Vec<String> = [clean(&scene.now.artist), clean(&scene.now.album)]
        .into_iter()
        .flatten()
        .map(|s| caps(&s))
        .collect();
    let spine_style = Style::new(Font::Bold, (thick as f32 * 0.72).clamp(28.0, 60.0)).tracked(0.04);
    let spine_len = sh - 60;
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
    d.spine_text(spine_style, &spine_line, 10, 30, spine_len, thick, INK);
}

/// The case in `space`, in the view of the mockup. Returns the panel rect
/// that it covers.
fn case_view(d: &mut Draw, scene: &Scene, ground: Colour, space: Rect) -> Rect {
    // The sizes of the approved mockup, in units of the case width. The
    // insert is one folded sheet: the front, the spine on the left side and
    // a flap at the back. It stops short of the edges of the case.
    // The insert stops short of the edges: clear plastic shows at its
    // left, more at its right, and above it. The insert with its spine is
    // 0.59 as wide as it is high.
    let (side, ins_wu) = (0.03, 0.9);
    let (top_gap, foot_gap) = (0.07, 0.03);
    let height = ins_wu / 0.59 + top_gap + foot_gap;
    let depth = 0.16;
    let mut v = View::new();
    let corners: Vec<(f32, f32)> = [0.0, 1.0]
        .iter()
        .flat_map(|&x| [0.0, height].map(move |y| (x, y)))
        .flat_map(|(x, y)| [0.0, depth].map(move |z| (x, y, z)))
        .map(|(x, y, z)| v.p(x, y, z))
        .collect();
    let x0 = corners.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    let x1 = corners.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let y0 = corners.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let y1 = corners.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    v.s = (space.w as f32 / (x1 - x0)).min(space.h as f32 / (y1 - y0));
    v.ox = space.x as f32 - x0 * v.s;
    v.oy = space.y as f32 + (space.h as f32 - (y1 - y0) * v.s) / 2.0 - y0 * v.s;
    let p = |x: f32, y: f32, z: f32| v.p(x, y, z);
    let edge = if ground == INK { PAPER } else { INK };
    let px = 1.0 / v.s;

    // The plastic: front, right side and top, lighter than the ground.
    let faces = [
        Face::new(
            &v,
            [0.0, height, 0.0],
            [px, 0.0, 0.0],
            [0.0, -px, 0.0],
            v.s,
            height * v.s,
        ),
        Face::new(
            &v,
            [1.0, height, 0.0],
            [0.0, 0.0, px],
            [0.0, -px, 0.0],
            depth * v.s,
            height * v.s,
        ),
        Face::new(
            &v,
            [0.0, height, 0.0],
            [px, 0.0, 0.0],
            [0.0, 0.0, px],
            v.s,
            depth * v.s,
        ),
    ];
    for f in &faces {
        let r = f.bounds();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                if f.uv(x, y).is_some() {
                    d.canvas.set(x, y, clear_over(x, y, ground));
                }
            }
        }
    }
    // The back edges show through the plastic.
    for (a, b) in [
        (p(0.0, 0.0, depth), p(0.0, height, depth)),
        (p(0.0, 0.0, depth), p(1.0, 0.0, depth)),
        (p(0.0, 0.0, 0.0), p(0.0, 0.0, depth)),
    ] {
        shapes::line(&mut d.canvas, a, b, 2.0, edge);
    }

    // The insert. The sheet is a little inside the plastic.
    let skin = 0.012;
    let ins_top = height - top_gap;
    let ins_w = (ins_wu * v.s) as i32;
    let ins_h = ((height - top_gap - foot_gap) * v.s) as i32;
    // The sheet is folded at its left and goes on along the back: its top
    // edge shows through the top of the case.
    let back_z = depth - skin;
    for (a, b) in [
        (p(side, ins_top, skin), p(side, ins_top, back_z)),
        (
            p(side, ins_top, back_z),
            p(side + ins_wu * 0.7, ins_top, back_z),
        ),
        (p(side, ins_top, back_z), p(side, foot_gap, back_z)),
    ] {
        shapes::line(&mut d.canvas, a, b, 4.0, PAPER);
    }
    let mut flat = Draw {
        canvas: Canvas::new(ins_w as u32, ins_h as u32, PAPER),
        profile: d.profile,
        tone: d.tone,
        portrait: d.portrait,
    };
    let left = insert_front(&mut flat, scene, ground);
    let front = Face::new(
        &v,
        [side, ins_top, skin],
        [px, 0.0, 0.0],
        [0.0, -px, 0.0],
        ins_w as f32,
        ins_h as f32,
    );
    front.paint(d, &flat.canvas);
    if let Some(art) = scene.art.as_ref() {
        let side_px = (ins_w - left) as u32;
        let mut img = fit_image(art, side_px, side_px, Fit::COVER_CENTRE);
        tone::lift_shadows(&mut img, d.tone.lift);
        front.paint_photo(d, &img, left as f32, 0.0);
    }

    // Light on the plastic: two bands across the front.
    let glare = &faces[0];
    let r = glare.bounds();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if let Some((u, vv)) = glare.uv(x, y) {
                let t = (u + vv * 0.55) / v.s;
                let lit = (0.42..0.5).contains(&t) || (0.56..0.59).contains(&t);
                if lit && x % 2 == 0 && y % 2 == 0 {
                    d.canvas.set(x, y, PAPER);
                }
            }
        }
    }

    // The edges of the case, and the line of the lid near the top.
    let lid = height - 0.035;
    for (a, b) in [
        (p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0)),
        (p(1.0, 0.0, 0.0), p(1.0, height, 0.0)),
        (p(0.0, height, 0.0), p(1.0, height, 0.0)),
        (p(0.0, 0.0, 0.0), p(0.0, height, 0.0)),
        (p(1.0, 0.0, 0.0), p(1.0, 0.0, depth)),
        (p(1.0, 0.0, depth), p(1.0, height, depth)),
        (p(0.0, height, depth), p(1.0, height, depth)),
        (p(0.0, height, 0.0), p(0.0, height, depth)),
        (p(1.0, height, 0.0), p(1.0, height, depth)),
    ] {
        shapes::line(&mut d.canvas, a, b, 4.0, edge);
    }
    for (a, b) in [
        (p(0.0, lid, 0.0), p(1.0, lid, 0.0)),
        (p(1.0, lid, 0.0), p(1.0, lid, depth)),
    ] {
        shapes::line(&mut d.canvas, a, b, 2.0, edge);
    }
    // The front edges catch the light.
    let (a, b) = (p(0.0, 0.03, 0.0), p(0.0, height - 0.03, 0.0));
    shapes::line(
        &mut d.canvas,
        (a.0 + 6.0, a.1),
        (b.0 + 6.0, b.1),
        2.0,
        PAPER,
    );
    let (a, b) = (p(1.0, 0.03, 0.0), p(1.0, height - 0.03, 0.0));
    shapes::line(
        &mut d.canvas,
        (a.0 + 6.0, a.1),
        (b.0 + 6.0, b.1),
        2.0,
        PAPER,
    );
    Rect::new(
        x0.mul_add(v.s, v.ox) as i32,
        y0.mul_add(v.s, v.oy) as i32,
        ((x1 - x0) * v.s) as u32,
        ((y1 - y0) * v.s) as u32,
    )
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
        Rect::new(m, m, (w as f32 * 0.36) as u32, (h - 2 * m - stamp_h) as u32)
    };
    let case = case_view(d, scene, ground, space);
    let service = caps(&scene.service);
    let (_, service) = fit_line(small(), &service, case.w as f32, 30.0);
    sticker(
        d,
        &service,
        m,
        case.bottom() + 36,
        Align::Left,
        INK,
        Some(PAPER),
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
    let st = sticker(d, state(scene), col.x, col.y, Align::Left, INK, Some(PAPER));
    let text = Rect::new(
        col.x,
        st.bottom() + 40,
        col.w,
        (col.bottom() - st.bottom() - 40) as u32,
    );
    let max_px = if d.portrait { 120.0 } else { 160.0 };
    title_block(d, scene, text, max_px, fg);

    // The tape, out of its case.
    let tape_y = h - m - (tape_w as f32 * TAPE_SHAPE) as i32;
    let label = TapeLabel {
        top: clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone()),
        foot: None,
        paper: PAPER,
        pen: INK,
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
            (x - s * 0.55, y - s * 0.4),
            (x - s * 0.55, y + s * 0.4),
        ],
        c,
    );
    d.canvas.fill(
        Rect::new(
            (x - s) as i32,
            (y - s * 0.12) as i32,
            (s * 0.5) as u32,
            (s * 0.24) as u32,
        ),
        c,
    );
}

/// The cover, a tape with a hand-written label and the insert as a ruled
/// track list.
pub(crate) fn mixtape(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);
    let m = 60;
    let pen = Colour::Blue;
    let (cover, text, tape, card) = if d.portrait {
        let cover = Rect::new(m, m, 520, 520);
        let text = Rect::new(
            cover.right() + 50,
            m,
            (w - m - cover.right() - 50) as u32,
            520,
        );
        let tw = 700;
        let tape = Rect::new((w - tw) / 2, cover.bottom() + 50, tw as u32, 0);
        let card_y = tape.y + (tw as f32 * TAPE_SHAPE) as i32 + 40;
        (
            cover,
            text,
            tape,
            Rect::new(m, card_y, (w - 2 * m) as u32, (h - m - card_y) as u32),
        )
    } else {
        let cover = Rect::new(m, m, 600, 600);
        let text = Rect::new(
            m,
            cover.bottom() + 46,
            600,
            (h - m - cover.bottom() - 46) as u32,
        );
        let col_x = cover.right() + 60;
        let tw = w - m - col_x;
        let tape = Rect::new(col_x, m, tw as u32, 0);
        let card_y = m + (tw as f32 * TAPE_SHAPE) as i32 + 40;
        (
            cover,
            text,
            tape,
            Rect::new(col_x, card_y, tw as u32, (h - m - card_y) as u32),
        )
    };
    let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
    d.art_or_title(scene.art.as_ref(), cover, INK, &typeset);

    // Under the cover (beside it in portrait): the title, then who and from
    // where.
    let tf = fit_box(
        display(if d.portrait { 120.0 } else { 116.0 }),
        &caps(&scene.now.title),
        text.w as f32,
        text.h as f32 * 0.6,
        3,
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
        INK,
    );
    for (line, px) in [
        (clean(&scene.now.artist), 50.0),
        (clean(&scene.now.album), 38.0),
    ] {
        if let Some(line) = line {
            let (s, t) = fit_line(Style::new(Font::Bold, px), &line, text.w as f32, 30.0);
            base += 22.0 + s.px;
            d.line(s, &t, text.x, text.w as i32, base, Align::Left, INK);
        }
    }

    // The tape, with the album on a yellow label in blue pen.
    let label = TapeLabel {
        top: clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone()),
        foot: None,
        paper: Colour::Yellow,
        pen,
    };
    cassette(d, tape.x, tape.y, tape.w as i32, &label);

    // The insert: a ruled card with a red margin.
    d.canvas.fill(card, PAPER);
    d.canvas.outline(card, 4, INK);
    let head_h = 84;
    let foot_h = 84;
    let rows = 3;
    let row_h = (card.h as i32 - head_h - foot_h) / rows;
    let margin = card.x + 120;
    let inner = card.right() - 30;
    d.canvas
        .fill(Rect::new(margin, card.y + 4, 3, card.h - 8), Colour::Red);
    d.line(
        Style::new(Font::Bold, 34.0).tracked(0.12),
        "SIDE A",
        margin + 24,
        inner - margin,
        card.y as f32 + (head_h as f32 + 24.0) / 2.0,
        Align::Left,
        pen,
    );
    sticker(
        d,
        state(scene),
        inner,
        card.y + 14,
        Align::Right,
        Colour::Red,
        None,
    );
    for i in 0..=rows {
        let ry = card.y + head_h + i * row_h;
        d.canvas.fill(Rect::new(card.x + 4, ry, card.w - 8, 2), pen);
    }
    let tracks: [Option<&Track>; 3] = [Some(&scene.now), scene.next.as_ref(), scene.then.as_ref()];
    for (i, t) in tracks.iter().enumerate() {
        let Some(t) = t else { continue };
        let ry = card.y + head_h + i as i32 * row_h;
        let has_artist = clean(&t.artist).is_some();
        let title_px = (row_h as f32 * 0.4).min(54.0);
        let sub_px = (row_h as f32 * 0.26).clamp(28.0, 34.0);
        let block = title_px * 0.72
            + if has_artist {
                14.0 + sub_px * 0.72
            } else {
                0.0
            };
        let title_base = ry as f32 + (row_h as f32 - block) / 2.0 + title_px * 0.72;
        let num = Style::new(Font::Display, title_px * 1.1);
        d.line(
            num,
            &(i + 1).to_string(),
            margin + 24,
            60,
            title_base,
            Align::Left,
            pen,
        );
        let tx = margin + 90;
        let (s, line) = fit_line(
            Style::new(Font::Bold, title_px),
            &t.title,
            (inner - tx) as f32,
            30.0,
        );
        d.line(s, &line, tx, inner - tx, title_base, Align::Left, pen);
        if let Some(a) = clean(&t.artist) {
            let (s2, l2) = fit_line(
                Style::new(Font::Text, sub_px),
                &a,
                (inner - tx) as f32,
                28.0,
            );
            d.line(
                s2,
                &l2,
                tx,
                inner - tx,
                title_base + 14.0 + s2.cap_height(),
                Align::Left,
                pen,
            );
        }
        if i == 0 {
            arrow(
                d,
                margin - 18,
                (title_base - title_px * 0.36) as i32,
                70,
                Colour::Red,
            );
        }
    }
    let svc = caps(&scene.service);
    let (_, svc) = fit_line(small(), &svc, (card.w as f32) * 0.6, 30.0);
    sticker(
        d,
        &svc,
        inner,
        card.bottom() - foot_h + 12,
        Align::Right,
        Colour::Green,
        None,
    );
}

// ------------------------------------------------------------------ Tape deck

/// A transport key symbol, centred in `r`.
#[derive(Clone, Copy, PartialEq)]
enum Key {
    Rewind,
    Play,
    Pause,
    Forward,
    Stop,
}

fn key_symbol(d: &mut Draw, k: Key, r: Rect, c: Colour) {
    let cx = r.x as f32 + r.w as f32 / 2.0;
    let cy = r.y as f32 + r.h as f32 / 2.0;
    let s = (r.h as f32 * 0.36).min(r.w as f32 * 0.28);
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

/// The front of a hi-fi deck in `r`: the service and the state on the top
/// rail, the tape in the door and the transport keys.
fn deck(d: &mut Draw, scene: &Scene, r: Rect) {
    shapes::round_rect(&mut d.canvas, r, 24.0, INK);
    shapes::moulded_edge(&mut d.canvas, r, 24.0, 6);
    let inset = 40;
    let s = small();
    let rail_base = r.y as f32 + 34.0 + s.cap_height();
    let (ss, svc) = fit_line(s, &caps(&scene.service), r.w as f32 * 0.45, 30.0);
    d.line(
        ss,
        &svc,
        r.x + inset,
        r.w as i32 / 2,
        rail_base,
        Align::Left,
        PAPER,
    );
    let st = state(scene);
    let sw = shape(s, st).width as i32;
    let sx = r.right() - inset - sw;
    d.line(s, st, sx, sw + 4, rail_base, Align::Left, PAPER);
    let lamp = if scene.paused {
        Colour::Yellow
    } else {
        Colour::Green
    };
    d.canvas.disc(
        sx as f32 - 26.0,
        rail_base - s.cap_height() / 2.0,
        11.0,
        lamp,
    );

    // The keys at the foot.
    let key_h = 112;
    let keys_y = r.bottom() - 36 - key_h;
    // The door: the tape behind clear plastic.
    let door_top = (rail_base + 30.0) as i32;
    let door_h = keys_y - 30 - door_top;
    let tape_w = (((door_h - 56) as f32 / TAPE_SHAPE) as i32).min(r.w as i32 - 2 * inset - 56);
    let door_w = tape_w + 56;
    let door = Rect::new(
        r.x + (r.w as i32 - door_w) / 2,
        door_top,
        door_w as u32,
        door_h as u32,
    );
    shapes::moulded_edge(&mut d.canvas, door, 14.0, 6);
    let tape_h = (tape_w as f32 * TAPE_SHAPE) as i32;
    let label = TapeLabel {
        top: scene.now.title.clone(),
        foot: clean(&scene.now.artist),
        paper: PAPER,
        pen: INK,
    };
    cassette(
        d,
        door.x + 28,
        door.y + (door_h - tape_h) / 2,
        tape_w,
        &label,
    );
    // The glass catches the light at the top corners of the door.
    for (k, len) in [(0, 70), (22, 40)] {
        for i in 0..len {
            let (gx, gy) = (door.right() - 22 - k - i, door.y + 12 + i);
            if gx > door.x {
                d.canvas.fill(Rect::new(gx, gy, 4, 2), PAPER);
            }
        }
    }

    let keys = [Key::Rewind, Key::Play, Key::Pause, Key::Forward, Key::Stop];
    let down = if scene.paused { Key::Pause } else { Key::Play };
    let gap = 16;
    let row_w = r.w as i32 - 2 * inset;
    let kw = (row_w - gap * (keys.len() as i32 - 1)) / keys.len() as i32;
    for (i, &k) in keys.iter().enumerate() {
        let kx = r.x + inset + i as i32 * (kw + gap);
        let pressed = k == down;
        // A key that is down sits lower and shows its colour.
        let drop = if pressed { 12 } else { 0 };
        let key = Rect::new(kx, keys_y + drop, kw as u32, (key_h - drop) as u32);
        let face = if pressed { lamp } else { PAPER };
        shapes::round_rect(&mut d.canvas, key, 10.0, face);
        if !pressed {
            // The front edge of a key that is up.
            d.canvas.fill(
                Rect::new(kx + 6, key.bottom() - 10, (kw - 12) as u32, 4),
                INK,
            );
        }
        key_symbol(
            d,
            k,
            Rect::new(kx, keys_y + drop, kw as u32, (key_h - drop - 10) as u32),
            INK,
        );
    }
}

/// The cover, the title and the front of a hi-fi deck with the tape in it.
pub(crate) fn tape_deck(d: &mut Draw, scene: &Scene) {
    let ground = cover_ink(scene, Colour::Blue);
    let fg = text_on(ground);
    let (w, h) = (d.w(), d.h());
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let m = 60;
    let typeset = clean(&scene.now.album).unwrap_or_else(|| scene.now.title.clone());
    let (cover, title, info, deck_r) = if d.portrait {
        let cover = Rect::new(m, m, 520, 520);
        let title = Rect::new(
            cover.right() + 50,
            m,
            (w - m - cover.right() - 50) as u32,
            520,
        );
        let info = Rect::new(m, cover.bottom() + 40, (w - 2 * m) as u32, 200);
        let deck_y = info.bottom() + 30;
        (
            cover,
            title,
            info,
            Rect::new(m, deck_y, (w - 2 * m) as u32, (h - m - deck_y) as u32),
        )
    } else {
        let cover = Rect::new(m, m, 620, 620);
        let col_x = cover.right() + 60;
        let title = Rect::new(col_x, m, (w - m - col_x) as u32, 330);
        let info = Rect::new(
            m,
            cover.bottom() + 40,
            620,
            (h - m - cover.bottom() - 40) as u32,
        );
        let deck_y = title.bottom() + 30;
        (
            cover,
            title,
            info,
            Rect::new(
                col_x,
                deck_y,
                (w - m - col_x) as u32,
                (h - m - deck_y) as u32,
            ),
        )
    };
    d.art_or_title(scene.art.as_ref(), cover, INK, &typeset);
    let tf = fit_box(
        display(if d.portrait { 130.0 } else { 140.0 }),
        &caps(&scene.now.title),
        title.w as f32,
        title.h as f32,
        if d.portrait { 4 } else { 3 },
        0.9,
        52.0,
    );
    d.lines(
        &tf,
        title.x,
        title.w as i32,
        title.y as f32,
        0.9,
        Align::Left,
        fg,
    );

    let mut base = info.y as f32;
    let lines: [(Option<String>, Style); 3] = [
        (clean(&scene.now.artist), Style::new(Font::Bold, 60.0)),
        (
            clean(&scene.now.album).map(|a| caps(&a)),
            Style::new(Font::Bold, 40.0).tracked(0.06),
        ),
        (
            scene.next.as_ref().map(|n| format!("NEXT · {}", n.title)),
            Style::new(Font::Bold, 36.0),
        ),
    ];
    for (i, (line, style)) in lines.into_iter().enumerate() {
        let Some(line) = line else { continue };
        let (s, t) = fit_line(style, &line, info.w as f32, 30.0);
        base += if i == 0 {
            s.cap_height()
        } else {
            24.0 + s.cap_height()
        };
        if base > info.bottom() as f32 {
            break;
        }
        d.line(s, &t, info.x, info.w as i32, base, Align::Left, fg);
    }
    deck(d, scene, deck_r);
}

//! Tube for the small panels: the layout for a film or a TV episode.
//!
//! The layout has the spirit of the 13.3" Tube, but it is not a copy at a
//! smaller scale. It keeps the one idea: a portable television in a room,
//! with the poster on its screen, and the show or the film in tall
//! capitals. A small panel shows fewer items:
//!
//! - The headline: the show of an episode, or the film.
//! - A yellow box with the series and the episode.
//! - One row: the title of the episode. A film has its year, its runtime
//!   and its rating there.
//! - Two labels with the state and the service.
//!
//! In landscape, the text stands on the line of the floor, at the right
//! of the television, and the labels are on the floor. In portrait, the
//! television is above a band of floor, and the text is below it.
//!
//! The sizes come from [`Sizes`], as for Standard.

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::nowplaying::{Align, Draw};
use crate::small::Sizes;
use crate::small_music::{cut, tag, tag_width};
use crate::text::{self, Fitted, Font, Style, caps, fit_box, fit_line};
use crate::video::{
    Place, Set, TUBE, Video, clean, episode_title, headline, runtime, state, television, with_cap,
};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// The television in the pixels of its drawing: the left edge, the right
/// edge, the tip of the aerial, the line of the floor and the bottom of
/// the feet.
const TV_LEFT: f32 = 80.0;
const TV_RIGHT: f32 = 620.0;
const TV_TOP: f32 = 116.0;
const FLOOR: f32 = 628.0;
const TV_FEET: f32 = 687.0;

/// How much taller the capitals of the headline are than the capitals of
/// the display font, at minimum. A short headline is taller, to `TALLEST`.
const TALL: f32 = 1.75;
const TALLEST: f32 = 2.3;
/// The same for the box and the row.
const ROW_TALL: f32 = 1.4;
/// In portrait, the television keeps this part of the width of the panel
/// if the headline can give it the room.
const TV_LEAST: f32 = 0.45;
/// The lowest headline that gives room to the television, as a part of
/// the height of the panel.
const HEAD_LEAST: f32 = 0.12;
/// One line of an episode title keeps this part of the row size. A title
/// that is too long for that gets two lines.
const ROW_ONE_LINE: f32 = 0.85;
/// The space between two lines of the headline, as a part of the height
/// of its capitals.
const LINE_GAP: f32 = 0.21;

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.005)
}

/// The headline in tall capitals: the largest that fit in a box.
struct Headline {
    f: Fitted,
    stretch: f32,
    gap: i32,
}

impl Headline {
    fn fit(text: &str, w: i32, hmax: f32, lines: usize, min_px: f32) -> Self {
        let cap = display(100.0).cap_height() / 100.0;
        let start = (hmax / TALL / cap).max(min_px);
        // The ink of a heavy letter can be 1 or 2 pixels wider than its
        // advance.
        let f = fit_box(
            display(start),
            &caps(text),
            (w - 4) as f32,
            hmax / TALL,
            lines,
            0.9,
            min_px,
        );
        let n = f.lines.len().max(1) as f32;
        let natural = f.style.cap_height().ceil();
        let stretch = (hmax / (natural * (n + LINE_GAP * (n - 1.0)))).clamp(TALL, TALLEST);
        let gap = (natural * stretch * LINE_GAP) as i32;
        Self { f, stretch, gap }
    }

    fn height(&self) -> i32 {
        let n = self.f.lines.len().max(1) as i32;
        let cap = (self.f.style.cap_height().ceil() * self.stretch) as i32;
        n * cap + (n - 1) * self.gap
    }

    /// Returns the bottom.
    fn draw(&self, d: &mut Draw, x: i32, w: i32, top: i32) -> i32 {
        d.tall_block(&self.f, x, w, top, self.stretch, self.gap, Align::Left, INK)
    }
}

/// The words for the yellow box: the full words, and the short form for a
/// narrow column.
fn boxed(v: &Video) -> Option<(String, String)> {
    match (clean(&v.season), clean(&v.episode)) {
        (Some(s), Some(e)) => Some((format!("SERIES {s} · EPISODE {e}"), format!("S{s} · E{e}"))),
        (None, Some(e)) => Some((format!("EPISODE {e}"), format!("E{e}"))),
        (Some(s), None) => Some((format!("SERIES {s}"), format!("S{s}"))),
        _ => None,
    }
}

/// The year and the runtime of a film, with the longest form first.
fn facts(v: &Video) -> Vec<String> {
    let both: Vec<String> = [clean(&v.year), runtime(v)].into_iter().flatten().collect();
    let mut out = vec![both.join(" · ")];
    if both.len() == 2 {
        out.push(both[1].clone());
        out.push(both[0].clone());
    }
    out.retain(|t| !t.is_empty());
    out
}

/// The sizes of the box, the row and the labels on this panel.
#[derive(Clone, Copy)]
struct Parts {
    /// The height of the tall capitals in the row.
    row_cap: f32,
    /// The smallest height of those capitals.
    row_min: f32,
    box_h: i32,
    gap: i32,
    label_px: f32,
    label_h: i32,
}

impl Parts {
    fn new(s: &Sizes) -> Self {
        Self {
            row_cap: s.artist.round(),
            row_min: (s.small * 0.92).round(),
            box_h: (s.small * 2.1).round() as i32,
            gap: (s.small * 0.7).round() as i32,
            label_px: s.small,
            // The height of a label of `small_music::tag`.
            label_h: (s.small * 1.9).round() as i32,
        }
    }

    fn has_row(v: &Video) -> bool {
        episode_title(v).is_some() || !facts(v).is_empty() || clean(&v.rating).is_some()
    }

    /// The title of the episode for a row `w` px wide. Lines come before
    /// size: one line that keeps `ROW_ONE_LINE` of the row size, or two
    /// balanced lines at the largest size that fits. The size goes to
    /// `row_min` only for two lines. The second line loses its end if the
    /// title is still too long.
    fn episode_row(&self, v: &Video, w: i32) -> Option<Fitted> {
        let t = caps(&episode_title(v)?);
        let style = with_cap(Font::Display, self.row_cap / ROW_TALL);
        let min = with_cap(Font::Display, self.row_min / ROW_TALL);
        let one_min = (style.px * ROW_ONE_LINE).max(min.px);
        let (st, line) = fit_line(style, &t, w as f32, one_min);
        if !line.ends_with('…') {
            return Some(Fitted {
                style: st,
                lines: vec![line],
            });
        }
        // Two lines of almost the same width.
        let two = text::fit(style, &t, w as f32, 2, min.px);
        Some(crate::small::balance(two, &t, w as f32))
    }

    /// The space between the two lines of the title of an episode.
    fn row_gap(&self) -> i32 {
        (self.row_min * 0.35).round() as i32
    }

    /// The height of the tall capitals of a fitted row.
    fn row_tall(f: &Fitted) -> i32 {
        (f.style.cap_height().ceil() * ROW_TALL) as i32
    }

    /// The height of the box and the row of this item in a column `w` px
    /// wide, with the space above each.
    fn rows_height(&self, v: &Video, w: i32) -> i32 {
        let mut h = 0;
        if boxed(v).is_some() {
            h += self.gap + self.box_h;
        }
        if Self::has_row(v) {
            h += self.gap + self.row_cap as i32;
        }
        // The second line of a long episode title, below the row.
        if let Some(f) = self.episode_row(v, w)
            && f.lines.len() > 1
        {
            h += self.row_gap() + Self::row_tall(&f);
        }
        h
    }

    /// One line of tall capitals, `cap` px tall, from `top`. The line
    /// becomes smaller to fit `w`, to `row_min`, and then loses its end.
    /// Returns the width of the line.
    #[allow(clippy::too_many_arguments)]
    fn tall_line(
        &self,
        d: &mut Draw,
        t: &str,
        x: i32,
        w: i32,
        top: i32,
        cap: f32,
        c: Colour,
    ) -> i32 {
        let style = with_cap(Font::Display, cap / ROW_TALL);
        let min = with_cap(Font::Display, self.row_min.min(cap) / ROW_TALL);
        let (style, t) = fit_line(style, t, w as f32, min.px);
        let tall = (style.cap_height().ceil() * ROW_TALL) as i32;
        let width = text::width(style, &t).ceil() as i32;
        let f = Fitted {
            style,
            lines: vec![t],
        };
        // A smaller line stays on the baseline of the row.
        let y = top + cap as i32 - tall;
        d.tall_block(&f, x, w, y, ROW_TALL, 0, Align::Left, c);
        width
    }

    /// The yellow box with the series and the episode: a black outline
    /// and a hard shadow. Returns the bottom of the box.
    fn series_box(&self, d: &mut Draw, long: &str, short: &str, x: i32, top: i32, w: i32) -> i32 {
        let line = (self.label_px / 8.0).round().max(2.0) as i32;
        let pad = (self.box_h as f32 * 0.3).round() as i32;
        let cap = (self.box_h as f32 * 0.5).round();
        let style = with_cap(Font::Display, cap / ROW_TALL);
        let room = w - 2 * pad - line - 1;
        // The full words, if they fit at their size. If not, the short
        // form.
        let t = if text::width(style, long) <= room as f32 {
            long
        } else {
            short
        };
        let (style, t) = fit_line(style, t, room as f32, style.px * 0.8);
        let tw = text::width(style, &t).ceil() as i32;
        let b = Rect::new(x, top, (tw + 2 * pad) as u32, self.box_h as u32);
        d.canvas.fill(b.offset(line + 1, line + 1), INK);
        d.canvas.fill(b, INK);
        d.canvas.fill(b.grow(-line), Colour::Yellow);
        let tall = (style.cap_height().ceil() * ROW_TALL) as i32;
        let f = Fitted {
            style,
            lines: vec![t],
        };
        d.tall_block(
            &f,
            x + pad,
            tw + 2,
            top + (self.box_h - tall) / 2,
            ROW_TALL,
            0,
            Align::Left,
            INK,
        );
        b.bottom()
    }

    /// The box and the row of this item, from `top`. The box and the row
    /// each have `gap` above them.
    fn rows(&self, d: &mut Draw, v: &Video, x: i32, w: i32, top: i32) {
        let mut y = top;
        if let Some((long, short)) = boxed(v) {
            y = self.series_box(d, &long, &short, x, y + self.gap, w);
        }
        if !Self::has_row(v) {
            return;
        }
        y += self.gap;
        if let Some(f) = self.episode_row(v, w) {
            // A smaller line stays on the baseline of the row.
            let top = y + self.row_cap as i32 - Self::row_tall(&f);
            d.tall_block(&f, x, w, top, ROW_TALL, self.row_gap(), Align::Left, INK);
            return;
        }
        // A film: the year and the runtime, then the rating in a red box.
        let rating = clean(&v.rating).map(|r| caps(&r));
        let rs = Style::new(Font::Bold, self.label_px);
        let pad = (self.label_px * 0.45).round() as i32;
        let rating_w = rating.as_ref().map_or(0, |r| {
            let r = text::ellipsize(rs, r, w as f32 * 0.4);
            text::width(rs, &r).ceil() as i32 + 2 * pad
        });
        let between = if rating_w > 0 { self.gap } else { 0 };
        let room = w - rating_w - between;
        // The longest facts that fit with all their letters.
        let style = with_cap(Font::Display, self.row_min / ROW_TALL);
        let all = facts(v);
        let shown = all
            .iter()
            .find(|t| text::width(style, t) <= room as f32)
            .or(all.last());
        let mut fx = x;
        if let Some(t) = shown {
            fx += self.tall_line(d, t, x, room, y, self.row_cap, INK) + between;
        }
        if let Some(r) = rating {
            let r = text::ellipsize(rs, &r, w as f32 * 0.4);
            let b = Rect::new(fx, y, rating_w as u32, self.row_cap as u32);
            d.canvas.fill(b, Colour::Red);
            let base = y as f32 + (self.row_cap + rs.cap_height()) / 2.0;
            d.line(rs, &r, b.x, b.w as i32, base, Align::Centre, PAPER);
        }
    }

    /// The two labels: the state in an outline, then the service on
    /// black. They are at the right of the width `w` from `x`, or at its
    /// left.
    fn labels(&self, d: &mut Draw, v: &Video, x: i32, w: i32, y: i32, right: bool) {
        let state = state(v, "NOW WATCHING");
        let service = caps(&v.service);
        let state_w = tag_width(state, self.label_px);
        if right {
            let r = tag(
                d,
                &service,
                self.label_px,
                x + state_w,
                w - state_w,
                y,
                true,
                INK,
            );
            tag(d, state, self.label_px, x, r.x - x, y, true, PAPER);
        } else {
            let r = tag(d, state, self.label_px, x, w, y, false, PAPER);
            let rest = x + w - r.right();
            tag(d, &service, self.label_px, r.right(), rest, y, false, INK);
        }
    }
}

/// The landscape scene for a television `tv_w` px wide in its drawing: the
/// scale of the television, the line of the floor, and the left edge and
/// the width of the text column. The television is not wider than 52 % of
/// the panel. The floor has room for the feet and for the labels below
/// them.
fn landscape(w: i32, h: i32, s: &Sizes, p: &Parts, tv_w: f32) -> (f32, i32, i32, i32) {
    let m = s.margin;
    let above = FLOOR - TV_TOP;
    let feet = TV_FEET - FLOOR;
    let k = (0.52 * w as f32 / tv_w)
        .min((h - 2 * m - p.gap - p.label_h) as f32 / (above + feet))
        .min((0.76 * h as f32 - m as f32) / above);
    let floor_h = ((feet * k).round() as i32 + p.gap + p.label_h + m).max((h as f32 * 0.24) as i32);
    let x = m + (tv_w * k).round() as i32 + (m as f32 * 0.75).round() as i32;
    (k, h - floor_h, x, w - m - x)
}

/// A portable television in a room, with the poster on its screen. The
/// show or the film is in tall capitals beside it.
pub(crate) fn tube(d: &mut Draw, v: &Video) {
    let (w, h) = (d.w(), d.h());
    let s = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = s.margin;
    let p = Parts::new(&s);
    // A wide picture has a wider set, to 4 : 3. A small panel has no room
    // for the 16 : 9 set of the 13.3" layout.
    let shape = v
        .art
        .as_ref()
        .map_or(0.0, |a| a.width() as f32 / a.height() as f32);
    let extra = (shape.min(4.0 / 3.0) * TUBE.1 - TUBE.0).max(0.0);
    let tv_w = TV_RIGHT - TV_LEFT + extra;
    let above = FLOOR - TV_TOP;
    let feet = TV_FEET - FLOOR;
    let line = (s.small / 8.0).round().max(2.0) as i32;
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), PAPER);

    if d.portrait {
        // The television, a band of floor, the text and the labels.
        let tw = w - 2 * m;
        // A headline that is too long for two lines gets more height and
        // four lines, and the television becomes smaller.
        let name = headline(v);
        let mut head_max = (h as f32 * 0.2).round();
        let mut head = Headline::fit(&name, tw, head_max, 2, s.title);
        if cut(&head.f) {
            head_max = (h as f32 * 0.3).round();
            head = Headline::fit(&name, tw, head_max, 4, s.title_min);
        }
        let rows_h = p.rows_height(v, tw);
        let after_band = 2 * p.gap;
        // The television has the room that the text of this item leaves.
        let room_for = |head: &Headline| {
            let text_h = head.height() + rows_h + 2 * p.gap + p.label_h;
            h - 2 * m - text_h - after_band - p.gap
        };
        let scale = |room: i32| (room as f32 / (above + feet)).min(0.8 * w as f32 / tv_w);
        let mut room = room_for(&head);
        // The television keeps a part of the width. If the text leaves it
        // less, the headline becomes lower, to a limit.
        let short = TV_LEAST * w as f32 / tv_w * (above + feet) - room as f32;
        if short > 0.0 && !cut(&head.f) {
            let lower = (head.height() as f32 - short).max(h as f32 * HEAD_LEAST);
            let again = Headline::fit(&name, tw, lower.round(), 2, s.title);
            if !cut(&again.f) && again.height() < head.height() {
                head = again;
                room = room_for(&head);
            }
        }
        let k = scale(room);
        // On a tall panel, the width gives the size of the television.
        // The room that it does not use is wall above it, and the text
        // stays in one group with the labels.
        let spare = (room as f32 - (above + feet) * k).max(0.0);
        let floor_y = m + (above * k + spare).round() as i32;
        let band_end = floor_y + (feet * k).round() as i32 + p.gap;
        let left = (w as f32 - tv_w * k) / 2.0;
        let pl = Place {
            k,
            ox: left - TV_LEFT * k,
            oy: floor_y as f32 - FLOOR * k,
        };
        d.canvas.fill(
            Rect::new(0, floor_y, w as u32, (band_end - floor_y) as u32),
            Colour::Red,
        );
        d.canvas
            .fill(Rect::new(0, floor_y - line / 2, w as u32, line as u32), INK);
        d.canvas.fill(
            Rect::new(0, band_end - line / 2, w as u32, line as u32),
            INK,
        );
        television(d, v, Set { pl, extra }, Colour::Red);

        let labels_y = h - m - p.label_h;
        let top = band_end + after_band;
        let bottom = head.draw(d, m, tw, top);
        p.rows(d, v, m, tw, bottom);
        p.labels(d, v, m, tw, labels_y, false);
        return;
    }

    // Landscape: the television at the left. The labels are on the floor,
    // below the feet of the television.
    let (k, floor_y, x, cw) = landscape(w, h, &s, &p, tv_w);
    let floor_h = h - floor_y;
    let pl = Place {
        k,
        ox: m as f32 - TV_LEFT * k,
        oy: floor_y as f32 - FLOOR * k,
    };
    d.canvas
        .fill(Rect::new(0, floor_y, w as u32, floor_h as u32), Colour::Red);
    d.canvas
        .fill(Rect::new(0, floor_y - line / 2, w as u32, line as u32), INK);
    television(d, v, Set { pl, extra }, Colour::Red);
    p.labels(d, v, m, w - 2 * m, h - m - p.label_h, true);

    // The text stands on the line of the floor: the row is at a constant
    // position, and the headline is above it.
    let bottom = floor_y - (s.title * 0.6).round() as i32;
    let rows_h = p.rows_height(v, cw);
    let room = (bottom - rows_h - m) as f32;
    let name = headline(v);
    let mut head = Headline::fit(&name, cw, room.min(h as f32 * 0.36), 3, s.title);
    if cut(&head.f) {
        // A headline that is too long gets all the height of the wall,
        // and the smallest title size.
        head = Headline::fit(&name, cw, room, 5, s.title_min);
    }
    let top = bottom - rows_h - head.height();
    let after = head.draw(d, x, cw, top);
    p.rows(d, v, x, cw, after);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Orientation;
    use crate::nowplaying::ArtTone;
    use crate::video::{Kind, Layout, render};
    use gatefold_panel::PanelProfile;
    use image::{Rgb, RgbImage};

    fn panels() -> Vec<PanelProfile> {
        [
            "inky-impression-57-7colour",
            "inky-impression-4-7colour",
            "inky-impression-4-spectra6",
            "inky-impression-73-7colour",
            "inky-impression-73-spectra6",
        ]
        .map(|id| PanelProfile::by_id(id).expect("a panel"))
        .to_vec()
    }

    fn episode(title: &str) -> Video {
        Video {
            kind: Kind::Episode,
            title: title.into(),
            show: Some("Marlow Fen".into()),
            season: Some("2".into()),
            episode: Some("5".into()),
            year: Some("2023".into()),
            rating: Some("12".into()),
            runtime_min: Some(52),
            art: None,
            service: "Jellyfin".into(),
            paused: false,
        }
    }

    fn film(title: &str) -> Video {
        Video {
            kind: Kind::Film,
            title: title.into(),
            show: None,
            season: None,
            episode: None,
            year: Some("2024".into()),
            rating: Some("15".into()),
            runtime_min: Some(131),
            art: None,
            service: "Plex".into(),
            paused: false,
        }
    }

    const LONG: &str = "The Long Harbour and the Night of the Seven Lanterns";

    fn sizes(p: &PanelProfile) -> Sizes {
        let short = p.width.min(p.height) as f32;
        Sizes::new(short, |mm| mm * p.ppi() / 25.4)
    }

    #[test]
    fn tube_draws_on_each_small_panel() {
        let poster = RgbImage::from_pixel(200, 300, Rgb([30, 60, 200]));
        let still = RgbImage::from_pixel(320, 180, Rgb([200, 40, 40]));
        for p in panels() {
            for art in [None, Some(poster.clone()), Some(still.clone())] {
                for mut v in [
                    episode("The Flood Gate"),
                    film("The Long Harbour"),
                    film(LONG),
                ] {
                    v.art = art.clone();
                    for paused in [false, true] {
                        v.paused = paused;
                        for o in [Orientation::Landscape, Orientation::Portrait] {
                            let f = render(&v, Layout::Tube, &p, o, ArtTone::default());
                            assert_eq!((f.width(), f.height()), (p.width, p.height));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_television_and_the_labels_have_their_room() {
        // In landscape, the tip of the aerial is in the picture, the
        // labels are below the feet, and the column has room for a word.
        for p in panels() {
            let (w, h) = (p.width as i32, p.height as i32);
            let s = sizes(&p);
            let parts = Parts::new(&s);
            for extra in [0.0, 4.0 / 3.0 * TUBE.1 - TUBE.0] {
                let (k, floor_y, x, cw) = landscape(w, h, &s, &parts, TV_RIGHT - TV_LEFT + extra);
                let aerial = floor_y as f32 - (FLOOR - TV_TOP) * k;
                assert!(aerial >= s.margin as f32 - 1.0, "{}: {aerial}", p.id);
                let feet = floor_y as f32 + (TV_FEET - FLOOR) * k;
                let labels = h - s.margin - parts.label_h;
                assert!(labels as f32 >= feet + parts.gap as f32 - 1.0, "{}", p.id);
                assert!(cw as f32 >= s.title * 5.0, "{}: {cw}", p.id);
                assert_eq!(x + cw, w - s.margin);
            }
        }
    }

    #[test]
    fn a_headline_keeps_all_its_letters() {
        for p in panels() {
            let (w, h) = (p.width as i32, p.height as i32);
            let s = sizes(&p);
            let parts = Parts::new(&s);
            for v in [
                episode("The Flood Gate"),
                film("The Long Harbour"),
                film(LONG),
            ] {
                // Landscape, with the narrow column of a wide picture.
                let tv_w = TV_RIGHT - TV_LEFT + 4.0 / 3.0 * TUBE.1 - TUBE.0;
                let (_, floor_y, _, cw) = landscape(w, h, &s, &parts, tv_w);
                let bottom = floor_y - (s.title * 0.6).round() as i32;
                let room = (bottom - parts.rows_height(&v, cw) - s.margin) as f32;
                let name = headline(&v);
                let usual = Headline::fit(&name, cw, room.min(h as f32 * 0.36), 3, s.title);
                let all = Headline::fit(&name, cw, room, 5, s.title_min);
                assert!(!cut(&usual.f) || !cut(&all.f), "{}: {name}", p.id);
                if v.title != LONG {
                    assert!(!cut(&usual.f), "{}: {name}", p.id);
                }
                assert!(all.height() as f32 <= room + 1.0);
                // Portrait: the panel is `h` px wide.
                let tw = h - 2 * s.margin;
                let two = Headline::fit(&name, tw, (w as f32 * 0.2).round(), 2, s.title);
                let four = Headline::fit(&name, tw, (w as f32 * 0.3).round(), 4, s.title_min);
                assert!(!cut(&two.f) || !cut(&four.f), "{}: {name}", p.id);
            }
        }
    }

    #[test]
    fn a_long_episode_title_gets_two_lines() {
        for p in panels() {
            let s = sizes(&p);
            let parts = Parts::new(&s);
            let w = (s.title * 6.0) as i32;
            let short = parts.episode_row(&episode("The Flood Gate"), w).unwrap();
            assert_eq!(short.lines, ["THE FLOOD GATE"]);
            let long = episode("What the Water Remembered When the Flood Gate Opened");
            let f = parts.episode_row(&long, (s.title * 9.0) as i32).unwrap();
            assert_eq!(f.lines.len(), 2, "{}", p.id);
            // The capitals of the row are not smaller than the state line.
            let cap = f.style.cap_height() * ROW_TALL;
            assert!(
                cap >= Style::new(Font::Bold, s.small).cap_height(),
                "{}",
                p.id
            );
            // A film has no episode row.
            assert!(parts.episode_row(&film("The Long Harbour"), w).is_none());
        }
    }

    #[test]
    fn an_episode_title_gets_lines_before_it_gets_small() {
        for p in panels() {
            let s = sizes(&p);
            let parts = Parts::new(&s);
            let full = with_cap(Font::Display, parts.row_cap / ROW_TALL);
            let min = with_cap(Font::Display, parts.row_min / ROW_TALL);
            let long = episode("What the Water Remembered When the Flood Gate Opened");
            let t = caps(&long.title);
            // A row with room for half of the title at the full size: two
            // lines at that size, not two lines at the smallest size.
            let w = (text::width(full, &t) * 0.62) as i32;
            let f = parts.episode_row(&long, w).unwrap();
            assert_eq!(f.lines.len(), 2, "{}", p.id);
            assert!(f.style.px > min.px * 1.1, "{}: {}", p.id, f.style.px);
            assert!(!f.lines[1].ends_with('…'), "{}", p.id);
            // The height of the rows has the real height of the two lines.
            let one = parts.rows_height(&episode("The Flood Gate"), w);
            let two = parts.rows_height(&long, w);
            assert_eq!(two - one, parts.row_gap() + Parts::row_tall(&f), "{}", p.id);
            // One line stays one line if it keeps most of its size.
            let w = (text::width(full, &t) * 0.9) as i32;
            let f = parts.episode_row(&long, w).unwrap();
            assert_eq!(f.lines.len(), 1, "{}", p.id);
            assert!(f.style.px >= full.px * ROW_ONE_LINE - 0.01, "{}", p.id);
        }
    }

    #[test]
    fn the_box_and_the_facts_have_a_short_form() {
        let v = episode("The Flood Gate");
        assert_eq!(
            boxed(&v),
            Some(("SERIES 2 · EPISODE 5".to_string(), "S2 · E5".to_string()))
        );
        let f = film("The Long Harbour");
        assert_eq!(boxed(&f), None);
        assert_eq!(facts(&f), ["2024 · 2 H 11 MIN", "2 H 11 MIN", "2024"]);
        let mut bare = f.clone();
        bare.year = None;
        bare.runtime_min = None;
        assert!(facts(&bare).is_empty());
    }
}

//! Parts that the later small layouts share: the text column, the labels
//! and the flat drawings.
//!
//! A small panel has no room for the drawings of the 13.3" layouts, which
//! have text on them. Each drawing here is flat, has solid inks and has
//! no text.

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::nowplaying::{Align, Draw};
use crate::shapes;
use crate::small::Sizes;
use crate::small_music::{cut, tag, tag_width};
use crate::text::{self, Fitted, Font, Style, block_height, caps, fit, fit_box};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

/// The type of a title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Face {
    /// Heavy condensed capitals.
    Caps,
}

impl Face {
    pub(crate) fn style(self, px: f32) -> Style {
        Style::new(Font::Display, px).tracked(0.01)
    }

    pub(crate) fn leading(self) -> f32 {
        0.9
    }

    pub(crate) fn text(self, t: &str) -> String {
        caps(t)
    }
}

/// The texts of a column, from the most important.
pub(crate) struct Words<'a> {
    pub title: &'a str,
    /// The artist, the show or the author.
    pub second: Option<&'a str>,
    /// Small rows. The first row goes away first.
    pub rows: Vec<String>,
}

/// A title, a second line and small rows that fit in a box. The title is
/// the hero: a row goes away before the title loses letters, and the
/// title keeps 80 % or more of the size that it has with no rows.
#[derive(Clone, Debug)]
pub(crate) struct Column {
    pub face: Face,
    pub title: Fitted,
    pub second: Option<Fitted>,
    pub rows: Vec<String>,
    row: Style,
    second_gap: f32,
    row_gap: f32,
    row_step: f32,
}

/// The title keeps this part of its largest size when rows show.
const TITLE_KEEPS: f32 = 0.8;

impl Column {
    /// Fit `words` in `w` × `h`. The title is not larger than `most` and
    /// has `lines` lines at most.
    pub(crate) fn fit(
        z: &Sizes,
        face: Face,
        words: &Words,
        w: f32,
        h: f32,
        most: f32,
        lines: usize,
    ) -> Self {
        let title_text = face.text(words.title);
        let second_style = Style::new(Font::Bold, z.artist);
        let second_one = words
            .second
            .map(|t| fit(second_style, t, w, 1, z.artist_min));
        // A long second line gets two lines before it gets "…".
        let second_two = words.second.map(|t| {
            let one = fit(second_style, t, w, 1, z.artist_min);
            if cut(&one) {
                let two = fit(second_style.with_px(z.artist_min), t, w, 2, z.artist_min);
                crate::small::balance(two, t, w)
            } else {
                one
            }
        });
        let make = |second: &Option<Fitted>, rows: &[String]| {
            let mut c = Self {
                face,
                title: Fitted {
                    style: face.style(z.title_min),
                    lines: Vec::new(),
                },
                second: second.clone(),
                rows: rows.to_vec(),
                row: Style::new(Font::Text, z.small),
                second_gap: z.artist * 0.6,
                row_gap: z.small * 1.0,
                row_step: z.small * 1.5,
            };
            let room = (h - c.rest()).max(0.0);
            c.title = fit_box(
                face.style(most.max(z.title_min)),
                &title_text,
                w - 4.0,
                room,
                lines,
                face.leading(),
                z.title_min,
            );
            c
        };
        let best = make(&second_one, &[]);
        // The second pass accepts a smaller title, so the second line
        // keeps its letters if the title can then keep its letters.
        // A row goes away before the second line loses letters: the
        // forms with a complete second line come first.
        for second in [&second_two, &second_one] {
            for keeps in [TITLE_KEEPS, 0.0] {
                for n in (0..=words.rows.len()).rev() {
                    let rows = &words.rows[words.rows.len() - n..];
                    let c = make(second, rows);
                    let large = c.title.style.px >= best.title.style.px * keeps;
                    if !cut(&c.title) && large && c.height() <= h {
                        return c;
                    }
                }
            }
        }
        best
    }

    /// True if the title lost letters.
    pub(crate) fn cut(&self) -> bool {
        cut(&self.title)
    }

    /// True if the second line lost letters.
    pub(crate) fn second_cut(&self) -> bool {
        self.second.as_ref().is_some_and(cut)
    }

    /// The height of the second line and the rows, with their gaps.
    fn rest(&self) -> f32 {
        let mut r = 0.0;
        if let Some(s) = &self.second {
            r += self.second_gap + block_height(s, 1.15);
        }
        if !self.rows.is_empty() {
            r += self.row_gap
                + self.row.cap_height()
                + self.row_step * (self.rows.len() as f32 - 1.0);
        }
        r
    }

    /// From the top of the title to the last baseline.
    pub(crate) fn height(&self) -> f32 {
        block_height(&self.title, self.face.leading()) + self.rest()
    }

    /// Draw the column with the top of the title at `top`. `inks` are for
    /// the title, the second line and the rows. Returns the last baseline.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        d: &mut Draw,
        x: i32,
        w: i32,
        top: f32,
        a: Align,
        inks: (Colour, Colour, Colour),
    ) -> f32 {
        let mut base = d.lines(&self.title, x, w, top, self.face.leading(), a, inks.0);
        if let Some(s) = &self.second {
            base = d.lines(s, x, w, base + self.second_gap, 1.15, a, inks.1);
        }
        for (i, row) in self.rows.iter().enumerate() {
            base += if i == 0 {
                self.row_gap + self.row.cap_height()
            } else {
                self.row_step
            };
            let t = text::ellipsize(self.row, row, w as f32);
            d.line(self.row, &t, x, w, base, a, inks.2);
        }
        base
    }
}

/// The state and the service as two labels. The two are in a row if they
/// fit. If not, PAUSED goes above the service, and a usual state goes
/// away: PAUSED never goes away.
pub(crate) struct Labels {
    state: Option<String>,
    service: String,
    px: f32,
    /// The two labels are in one row.
    row: bool,
}

impl Labels {
    pub(crate) fn fit(state: &str, paused: bool, service: &str, px: f32, w: i32) -> Self {
        let service = caps(service);
        let gap = (px * 0.5) as i32;
        let both = tag_width(state, px) + gap + tag_width(&service, px);
        let row = both <= w;
        Self {
            state: (row || paused).then(|| state.to_string()),
            service,
            px,
            row,
        }
    }

    /// True if the state and the service are in one row.
    pub(crate) fn in_row(&self) -> bool {
        self.row
    }

    fn tag_height(&self) -> i32 {
        (self.px * 1.9).round() as i32
    }

    pub(crate) fn height(&self) -> i32 {
        if self.state.is_some() && !self.row {
            2 * self.tag_height() + (self.px * 0.4) as i32
        } else {
            self.tag_height()
        }
    }

    /// Draw the labels in the width `w` from `x`, with their top at `y`.
    /// `right` puts them at the right. `fills` are for the state and the
    /// service. Returns the box of the labels.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        d: &mut Draw,
        x: i32,
        w: i32,
        y: i32,
        right: bool,
        fills: (Colour, Colour),
    ) -> Rect {
        let gap = (self.px * 0.5) as i32;
        let (a, b) = match (&self.state, self.row) {
            (Some(state), true) => {
                // Each label leaves the room that the other needs.
                let state_w = tag_width(state, self.px);
                let service_w = tag_width(&self.service, self.px);
                if right {
                    let room = w - gap - state_w;
                    let r = tag(
                        d,
                        &self.service,
                        self.px,
                        x + w - room,
                        room,
                        y,
                        true,
                        fills.1,
                    );
                    (
                        r,
                        tag(d, state, self.px, x, r.x - gap - x, y, true, fills.0),
                    )
                } else {
                    let r = tag(d, state, self.px, x, w - gap - service_w, y, false, fills.0);
                    let nx = r.right() + gap;
                    (
                        r,
                        tag(d, &self.service, self.px, nx, x + w - nx, y, false, fills.1),
                    )
                }
            }
            (Some(state), false) => {
                let r = tag(d, state, self.px, x, w, y, right, fills.0);
                let y2 = y + self.tag_height() + (self.px * 0.4) as i32;
                (r, tag(d, &self.service, self.px, x, w, y2, right, fills.1))
            }
            (None, _) => {
                let r = tag(d, &self.service, self.px, x, w, y, right, fills.1);
                (r, r)
            }
        };
        let (left, top) = (a.x.min(b.x), a.y.min(b.y));
        Rect::new(
            left,
            top,
            (a.right().max(b.right()) - left) as u32,
            (a.bottom().max(b.bottom()) - top) as u32,
        )
    }
}

/// Fills for the state label and the service label that show on `ground`.
pub(crate) fn label_fills(ground: Colour, paused: bool) -> (Colour, Colour) {
    let state = match (paused, ground) {
        (true, Colour::Red) => PAPER,
        (true, _) => Colour::Red,
        (false, Colour::Yellow) => PAPER,
        (false, _) => Colour::Yellow,
    };
    let service = if ground == INK { PAPER } else { INK };
    (state, service)
}

/// A flat compact cassette in `r`: a black shell with a white edge, a
/// label of `paper` with a band of `band`, a window and two hubs of `hub`.
pub(crate) fn cassette(d: &mut Draw, r: Rect, paper: Colour, band: Colour, hub: Colour) {
    let (w, h) = (r.w as f32, r.h as f32);
    let px = |f: f32| r.x + (w * f).round() as i32;
    let py = |f: f32| r.y + (h * f).round() as i32;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::new(
            px(x0),
            py(y0),
            (px(x1) - px(x0)).max(1) as u32,
            (py(y1) - py(y0)).max(1) as u32,
        )
    };
    let t = (w / 110.0).round().max(2.0) as i32;
    shapes::round_rect(&mut d.canvas, r, w * 0.035, INK);
    shapes::round_ring(&mut d.canvas, r, w * 0.035, t, PAPER);
    // The label and its band.
    let label = rect(0.06, 0.09, 0.94, 0.70);
    shapes::round_rect(&mut d.canvas, label, w * 0.012, paper);
    d.canvas.fill(rect(0.06, 0.16, 0.94, 0.27), band);
    // The window, with the two hubs and the tape between them.
    let window = rect(0.22, 0.36, 0.78, 0.62);
    shapes::round_rect(&mut d.canvas, window, h * 0.06, INK);
    d.canvas.fill(rect(0.42, 0.42, 0.58, 0.56), PAPER);
    let cy = r.y as f32 + h * 0.49;
    for fx in [0.32, 0.68] {
        let cx = r.x as f32 + w * fx;
        d.canvas.disc(cx, cy, h * 0.095, PAPER);
        d.canvas.disc(cx, cy, h * 0.062, hub);
        d.canvas.disc(cx, cy, h * 0.024, INK);
    }
    // The opening for the tape head, and the two holes.
    let pts = [
        (r.x as f32 + w * 0.20, r.y as f32 + h - t as f32),
        (r.x as f32 + w * 0.26, r.y as f32 + h * 0.79),
        (r.x as f32 + w * 0.74, r.y as f32 + h * 0.79),
        (r.x as f32 + w * 0.80, r.y as f32 + h - t as f32),
    ];
    for pair in pts.windows(2) {
        shapes::line(&mut d.canvas, pair[0], pair[1], t as f32, PAPER);
    }
    for fx in [0.36, 0.64] {
        d.canvas
            .disc(r.x as f32 + w * fx, r.y as f32 + h * 0.89, h * 0.03, PAPER);
    }
    d.keep(r);
}

/// The height of a cassette of this width.
pub(crate) fn cassette_height(w: i32) -> i32 {
    (w as f32 * 0.63).round() as i32
}

/// A drawing gives room to the text. `plans` go from the largest
/// drawing to the smallest. The first plan with a complete title applies.
/// A later plan applies if its title is complete and it shows more (a
/// complete second line, then more rows), or the same with a title that
/// is 10 % larger or more. If no title
/// is complete, the last plan applies.
pub(crate) fn best_plan<T>(plans: Vec<(T, Column)>) -> (T, Column) {
    let mut best: Option<(T, Column)> = None;
    let mut last = None;
    for (t, col) in plans {
        let complete = !col.cut();
        // What a plan shows: a complete second line, then its rows.
        let shows = |c: &Column| (!c.second_cut(), c.rows.len());
        let better = match &best {
            None => complete,
            Some((_, b)) => {
                complete
                    && (shows(&col) > shows(b)
                        || (shows(&col) == shows(b)
                            && col.title.style.px >= b.title.style.px * TITLE_GAINS))
            }
        };
        if better {
            best = Some((t, col));
        } else if best.is_none() {
            last = Some((t, col));
        }
    }
    best.or(last).expect("one plan or more")
}

/// A smaller drawing must make the title this much larger.
const TITLE_GAINS: f32 = 1.1;

/// The service as one line of capitals with letter space.
#[allow(clippy::too_many_arguments)]
pub(crate) fn service_line(
    d: &mut Draw,
    service: &str,
    z: &Sizes,
    x: i32,
    w: i32,
    base: f32,
    a: Align,
    c: Colour,
) {
    let service = caps(service);
    let style = crate::small::TRACKS
        .map(|t| Style::new(Font::Bold, z.small).tracked(t))
        .into_iter()
        .find(|s| text::width(*s, &service) <= w as f32)
        .unwrap_or(Style::new(Font::Bold, z.small).tracked(crate::small::TIGHT));
    let t = text::ellipsize(style, &service, w as f32);
    d.line(style, &t, x, w, base, a, c);
}

/// The first of `forms` that fits in `w`, or the last form.
pub(crate) fn first_fit(forms: &[String], style: Style, w: f32) -> Option<String> {
    forms
        .iter()
        .find(|t| text::width(style, t) <= w)
        .or(forms.last())
        .cloned()
}

/// The style of a small row of a [`Column`].
pub(crate) fn row_style(z: &Sizes) -> Style {
    Style::new(Font::Text, z.small)
}

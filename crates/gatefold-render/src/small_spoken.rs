//! Listing and Ticket for the small panels: the layouts for an audiobook
//! and for a podcast episode.
//!
//! Each layout has the spirit of its 13.3" layout, but it is not a copy at
//! a smaller scale. Each keeps its one idea:
//!
//! - Listing: a radio-guide listing. White stock, the cover with an
//!   outline, a slab of the cover ink with the series (or the show), the
//!   title in condensed capitals, the credits under black rules, and a
//!   black band at the foot. Audiobooks and podcasts use it.
//! - Ticket: an admission ticket on one ink of the show art. The stub has
//!   the episode number (or the date) very large. Podcasts only.
//!
//! A small panel shows fewer items. The Listing shows the second credit
//! only if the title keeps its letters. The Ticket does not show the
//! publisher.
//!
//! The sizes come from [`Sizes`], as for Standard.

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw};
use crate::small::{Sizes, TIGHT, TRACKS};
use crate::small_music::cut;
use crate::spoken::{Kind, Spoken, clean, cover_title, date, ink_of, number, publisher};
use crate::text::{self, Fitted, Font, Style, block_height, caps, fit_box};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn display(px: f32) -> Style {
    Style::new(Font::Display, px).tracked(0.005)
}

/// Display capitals `cap` px tall.
fn display_cap(cap: f32) -> Style {
    let ratio = display(100.0).cap_height() / 100.0;
    display(cap / ratio)
}

/// A title in the largest capitals that fit in `w` × `h`, from `max_px`
/// down to `min_px`.
fn title_box(t: &str, w: i32, h: f32, lines: usize, max_px: f32, min_px: f32) -> Fitted {
    // The ink of a heavy letter can be 1 or 2 pixels wider than its
    // advance.
    fit_box(
        display(max_px.max(min_px)),
        &caps(t),
        (w - 4) as f32,
        h.max(1.0),
        lines,
        0.9,
        min_px,
    )
}

/// The words of `t` on `n` lines, with the widest line as narrow as it can
/// be. `None` if the text has fewer words than lines.
fn stacked(t: &str, n: usize) -> Option<Vec<String>> {
    fn go(words: &[&str], n: usize, style: Style) -> (f32, Vec<String>) {
        if n == 1 {
            let l = words.join(" ");
            return (text::width(style, &l), vec![l]);
        }
        let mut best: Option<(f32, Vec<String>)> = None;
        for i in 1..=words.len() - (n - 1) {
            let first = words[..i].join(" ");
            let (rest_w, mut rest) = go(&words[i..], n - 1, style);
            let widest = text::width(style, &first).max(rest_w);
            if best.as_ref().is_none_or(|b| widest < b.0) {
                let mut lines = vec![first];
                lines.append(&mut rest);
                best = Some((widest, lines));
            }
        }
        best.expect("one break")
    }
    let t = caps(t);
    let words: Vec<&str> = t.split_whitespace().collect();
    // A title of many words has too many forms.
    if n == 0 || words.len() < n || words.len() > 12 {
        return None;
    }
    Some(go(&words, n, display(100.0)).1)
}

/// A title on `n` lines in the largest capitals that fit in `w` × `h`, to
/// `max_px`. `None` if that size is less than `min_px`.
fn stacked_fit(t: &str, n: usize, w: i32, h: f32, max_px: f32, min_px: f32) -> Option<Fitted> {
    let lines = stacked(t, n)?;
    let cap = display(100.0).cap_height() / 100.0;
    let room = (w - 4) as f32;
    let widest = |px: f32| {
        lines
            .iter()
            .map(|l| text::width(display(px), l))
            .fold(0.0, f32::max)
    };
    let mut px = max_px.min(h / (cap + 0.9 * (n as f32 - 1.0)));
    px = px.min(px * room / widest(px).max(1.0));
    while px >= min_px && widest(px) > room {
        px *= 0.98;
    }
    (px >= min_px).then(|| Fitted {
        style: display(px),
        lines,
    })
}

/// Small capitals with letter space: the widest letter space with which
/// `t` fits in `w`. Then the text loses its end.
fn spaced(font: Font, px: f32, t: &str, w: f32) -> (Style, String) {
    let style = TRACKS
        .map(|track| Style::new(font, px).tracked(track))
        .into_iter()
        .find(|st| line_width(*st, t) <= w)
        .unwrap_or(Style::new(font, px).tracked(TIGHT));
    (style, text::ellipsize(style, t, w))
}

/// The width of a line without the letter space after its last letter.
fn line_width(style: Style, t: &str) -> f32 {
    if t.is_empty() {
        return 0.0;
    }
    text::width(style, t) - style.px * style.tracking
}

/// The word for the kind of item, with the state: the long form, and the
/// short form for a narrow line. The short form of an item that plays is
/// no word: the service name is more important than the kind.
fn kind_words(s: &Spoken) -> Vec<String> {
    let k = match s.kind {
        Kind::Audiobook => "AUDIOBOOK",
        Kind::Podcast => "PODCAST",
    };
    if s.paused {
        vec![format!("{k} · PAUSED"), "PAUSED".to_string()]
    } else {
        vec![k.to_string(), String::new()]
    }
}

/// The sizes of the kind word that the foot line tries, as a part of its
/// full size.
const KIND_SCALES: [f32; 3] = [1.0, 0.85, 0.72];

/// The foot line: the kind of item at the left and the service at the
/// right. `kind` gives the style of the kind word for a letter space and
/// a part of its full size. If the two do not fit, the letter space
/// becomes smaller, then the kind word becomes smaller, then it gets its
/// short form (PAUSED only, or no word), and then the service loses its
/// end.
fn foot_fit(
    s: &Spoken,
    kind: impl Fn(f32, f32) -> Style,
    small: f32,
    w: i32,
) -> ((Style, String), (Style, String)) {
    let service = caps(&s.service);
    let between = small * 1.2;
    let words = kind_words(s);
    let service_style = |track: f32| Style::new(Font::Text, small).tracked(track);
    for word in &words {
        for scale in KIND_SCALES {
            for track in TRACKS {
                let (ks, ss) = (kind(track, scale), service_style(track));
                let total = line_width(ks, word) + between + line_width(ss, &service);
                if total <= w as f32 {
                    return ((ks, word.clone()), (ss, service));
                }
            }
        }
    }
    let (ks, ss) = (kind(TIGHT, KIND_SCALES[2]), service_style(TIGHT));
    let word = words.last().expect("one word").clone();
    let room = w as f32 - line_width(ks, &word) - between;
    let t = text::ellipsize(ss, &service, room.max(0.0));
    ((ks, word), (ss, t))
}

/// Draw the foot line on the baseline `base`.
#[allow(clippy::too_many_arguments)]
fn foot_line(
    d: &mut Draw,
    s: &Spoken,
    kind: impl Fn(f32, f32) -> Style,
    small: f32,
    x: i32,
    w: i32,
    base: f32,
    ink: Colour,
) {
    let ((ks, word), (ss, service)) = foot_fit(s, kind, small, w);
    d.line(ks, &word, x, w, base, Align::Left, ink);
    let sw = line_width(ss, &service).ceil() as i32;
    d.line(ss, &service, x + w - sw, sw + 8, base, Align::Left, ink);
}

// ------------------------------------------------------------------ Listing

/// A credit: a small label and a name under it.
struct Credit {
    label: (Style, String),
    name: Fitted,
    /// From the baseline of the label to the top of the name.
    gap: f32,
}

impl Credit {
    const LEADING: f32 = 1.05;

    fn fit(z: &Sizes, what: &str, name: &str, w: i32, px: f32, lines: usize) -> Self {
        let label = spaced(Font::Bold, z.small, what, w as f32);
        let name = fit_box(
            Style::new(Font::Bold, px),
            name,
            w as f32,
            px * Self::LEADING * lines as f32,
            lines,
            Self::LEADING,
            z.artist_min.min(px),
        );
        Self {
            label,
            name,
            gap: (z.small * 0.55).round(),
        }
    }

    /// From the top of the label capitals to the last baseline.
    fn height(&self) -> f32 {
        self.label.0.cap_height() + self.gap + block_height(&self.name, Self::LEADING)
    }

    /// Returns the last baseline.
    fn draw(&self, d: &mut Draw, x: i32, w: i32, top: f32) -> f32 {
        let base = top + self.label.0.cap_height();
        d.line(self.label.0, &self.label.1, x, w, base, Align::Left, INK);
        d.lines(
            &self.name,
            x,
            w,
            base + self.gap,
            Self::LEADING,
            Align::Left,
            INK,
        )
    }
}

/// A credit stays if the title has this part of the size that it has with
/// fewer credits.
const CREDIT_KEEPS: f32 = 0.8;

/// The rules and the spaces of the Listing on this panel.
#[derive(Clone, Copy)]
struct Rules {
    /// The thin rule between two credits, and the outline of the cover.
    line: i32,
    /// The heavy rule above the credits.
    heavy: i32,
    pad: i32,
    gap: i32,
}

impl Rules {
    fn new(z: &Sizes) -> Self {
        Self {
            line: (z.small / 8.0).round().max(2.0) as i32,
            heavy: (z.small / 4.5).round().max(3.0) as i32,
            pad: (z.small * 0.6).round() as i32,
            gap: (z.small * 0.8).round() as i32,
        }
    }

    /// The space of the thin rule between two credits.
    fn between(&self) -> f32 {
        (2 * self.pad + self.line) as f32
    }

    /// The height of the credits at the foot of a column, with the heavy
    /// rule above them.
    fn block(&self, list: &[Credit]) -> f32 {
        if list.is_empty() {
            return 0.0;
        }
        (self.heavy + self.pad) as f32
            + list.iter().map(Credit::height).sum::<f32>()
            + (list.len() - 1) as f32 * self.between()
    }
}

/// The credits of `all` for a column `w` px wide: the first `n`.
fn fit_credits(z: &Sizes, all: &[(&'static str, String)], n: usize, w: i32) -> Vec<Credit> {
    let name_px = [z.title * 0.95, z.artist];
    all.iter()
        .take(n)
        .enumerate()
        .map(|(i, (what, name))| Credit::fit(z, what, name, w, name_px[i], 2))
        .collect()
}

/// The title and the credits of the landscape column, `w` px wide and
/// `height` px from the top of the title to the last baseline of the
/// credits. The title is the hero: a credit goes away if the title is then
/// complete, or if it is then much larger.
fn column_fit(z: &Sizes, s: &Spoken, w: i32, height: f32, lines: usize) -> (Vec<Credit>, Fitted) {
    let r = Rules::new(z);
    let all = credits(s);
    let mut steps: Vec<(Vec<Credit>, Fitted, bool)> = (0..=all.len())
        .rev()
        .map(|n| {
            let list = fit_credits(z, &all, n, w);
            let room = height - r.block(&list) - r.gap as f32;
            let f = title_box(&s.title, w, room, lines, z.title * TITLE_MOST, z.title);
            // A title with no room for one line is not complete.
            let complete = !cut(&f) && block_height(&f, 0.9) <= room;
            (list, f, complete)
        })
        .collect();
    let px: Vec<f32> = steps.iter().map(|st| st.1.style.px).collect();
    let pick = (0..steps.len())
        .find(|&i| {
            let fewer = steps[i + 1..].iter().zip(&px[i + 1..]);
            steps[i].2
                && fewer
                    .into_iter()
                    .all(|(st, p)| !st.2 || px[i] >= p * CREDIT_KEEPS)
        })
        .unwrap_or(steps.len() - 1);
    let (list, f, complete) = steps.swap_remove(pick);
    if !complete {
        return (list, f);
    }
    // With these credits, a title that has spare room becomes larger, so
    // the column has no hole.
    let room = height - r.block(&list) - r.gap as f32;
    let grown = title_box(&s.title, w, room, lines, z.title * TITLE_GROWS, z.title);
    let f = if !cut(&grown) && grown.style.px > f.style.px {
        grown
    } else {
        f
    };
    // A title at the limit of the width can have room for one more line.
    // It gets that line if it keeps most of its size.
    let spare = room - block_height(&f, 0.9);
    let n = f.lines.len() + 1;
    if spare > f.style.px * 0.5 && n <= lines {
        // A title of four lines or more is at the limit of the width. It
        // must keep more of its size.
        let keeps = f.style.px * if n > 4 { LONG_KEEPS } else { LINE_KEEPS };
        let most = z.title * TITLE_GROWS;
        if let Some(more) = stacked_fit(&s.title, n, w, room, most, keeps.max(z.title)) {
            return (list, more);
        }
    }
    (list, f)
}

/// A title gets one more line to fill its room if it keeps this part of
/// its size.
const LINE_KEEPS: f32 = 0.9;

/// The same for a title that has four lines or more.
const LONG_KEEPS: f32 = 0.95;

/// The largest title of the landscape column, as a part of the usual title
/// size.
const TITLE_MOST: f32 = 2.4;

/// The largest title of a column that has spare room. The steps of the
/// credits use `TITLE_MOST`, so this size does not remove a credit.
const TITLE_GROWS: f32 = 3.4;

/// The two credits of an item: the larger one first.
fn credits(s: &Spoken) -> Vec<(&'static str, String)> {
    let (first, second) = match s.kind {
        Kind::Audiobook => match (clean(&s.narrator), clean(&s.by)) {
            (Some(n), a) => (Some(("READ BY", n)), a.map(|a| ("WRITTEN BY", a))),
            (None, Some(a)) => (Some(("WRITTEN BY", a)), None),
            _ => (None, None),
        },
        Kind::Podcast => {
            let out = date(s).map(|(dd, mm, yy)| ("OUT", format!("{dd} {mm} {yy}")));
            match publisher(s) {
                Some(p) => (Some(("FROM", p)), out),
                None => (out, None),
            }
        }
    };
    [first, second].into_iter().flatten().collect()
}

/// The lines of the slab: the series and the part, or the show and the
/// episode. A wide slab has them on one line. A narrow slab (`two` is
/// true) has the name on the first line and the number on the second. A
/// name that is too long loses its end, and the number stays.
fn slab_lines(s: &Spoken, style: Style, room: f32, two: bool) -> Vec<String> {
    let (name, tail) = match s.kind {
        Kind::Audiobook => (
            clean(&s.series),
            number(&s.part).map(|n| format!("PART {n}")),
        ),
        Kind::Podcast => (
            clean(&s.by),
            number(&s.episode).map(|n| format!("EPISODE {n}")),
        ),
    };
    // An audiobook with no series has no part to show.
    let tail = tail.filter(|_| name.is_some() || s.kind == Kind::Podcast);
    match (name.map(|n| caps(&n)), tail) {
        (Some(n), Some(t)) if two => vec![text::ellipsize(style, &n, room), t],
        (Some(n), Some(t)) => {
            let end = format!(" · {t}");
            let n = text::ellipsize(style, &n, room - text::width(style, &end));
            vec![format!("{n}{end}")]
        }
        (Some(n), None) => vec![text::ellipsize(style, &n, room)],
        (None, Some(t)) => vec![t],
        (None, None) => Vec::new(),
    }
}

/// The height of the foot band of the Listing.
fn band_height(w: i32, h: i32) -> i32 {
    (w.min(h) as f32 * 0.15).round() as i32
}

/// The landscape Listing: the side of the cover, and the left edge and
/// the width of the column. The cover has all the height above the band.
fn landscape(w: i32, h: i32, m: i32) -> (i32, i32, i32) {
    let side = h - band_height(w, h) - 2 * m;
    let x = m + side + (m as f32 * 0.8).round() as i32;
    (side, x, w - m - x)
}

/// The room for the text of the slab in a slab `w` px wide.
fn slab_room(z: &Sizes, w: i32) -> f32 {
    (w - 2 * Rules::new(z).pad) as f32
}

/// True if the slab has its two parts on two lines: a narrow slab.
fn slab_is_narrow(z: &Sizes, w: i32) -> bool {
    slab_room(z, w) < z.small * 15.0
}

fn slab_style(z: &Sizes) -> Style {
    Style::new(Font::Bold, z.small).tracked(0.04)
}

/// A radio-guide listing for a reading or an episode.
pub(crate) fn listing(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let full = w - 2 * m;
    let slab_ink = ink_of(
        s,
        match s.kind {
            Kind::Audiobook => Colour::Red,
            Kind::Podcast => Colour::Blue,
        },
    );
    let slab_ink = if slab_ink == PAPER { INK } else { slab_ink };
    let rules = Rules::new(&z);
    let Rules {
        line,
        heavy,
        pad,
        gap,
    } = rules;

    // The foot band.
    let band_h = band_height(w, h);
    let band = Rect::new(0, h - band_h, w as u32, band_h as u32);
    d.canvas.fill(band, INK);
    let kind_cap = (band_h as f32 * 0.38).round();
    let base = band.y as f32 + (band_h as f32 + kind_cap) / 2.0;
    foot_line(
        d,
        s,
        |track, scale| display_cap(kind_cap * scale).tracked(track.min(0.04)),
        z.small,
        m,
        full,
        base,
        PAPER,
    );

    // The slab: one line, or two lines in a narrow column. The panel
    // gives the form, and the item gives the number of lines.
    let slab_style = slab_style(&z);
    let slab_w = if d.portrait {
        full
    } else {
        landscape(w, h, m).2
    };
    let slab = slab_lines(
        s,
        slab_style,
        slab_room(&z, slab_w),
        slab_is_narrow(&z, slab_w),
    );
    let slab_step = (z.small * 1.35).round() as i32;
    // A slab with no text is a bar of the ink, not an empty label.
    let slab_h = if slab.is_empty() {
        (z.small * 0.6).round() as i32
    } else {
        (z.small * 2.0).round() as i32 + (slab.len() as i32 - 1) * slab_step
    };
    let all = credits(s);

    // The cover, the slab, and the boxes of the title and the credits.
    let (mut cover, slab_box, title_x, title_w, title_top, title_lines, credit_x, credit_w) =
        if d.portrait {
            let slab = Rect::new(m, m, full as u32, slab_h as u32);
            // The column beside the cover has room for the longest label.
            let label = Style::new(Font::Bold, z.small).tracked(TIGHT);
            let label_w = line_width(label, "WRITTEN BY").ceil() as i32 + 2;
            let side = ((full as f32 * 0.58).round() as i32).min(full - gap - label_w);
            let cover = Rect::new(m, slab.bottom() + gap, side as u32, side as u32);
            let cx = cover.right() + gap;
            let top = cover.bottom() + (z.title * 0.6).round() as i32;
            (cover, slab, m, full, top, 4, cx, w - m - cx)
        } else {
            let (side, cx, cw) = landscape(w, h, m);
            let cover = Rect::new(m, m, side as u32, side as u32);
            let slab = Rect::new(cx, m, cw as u32, slab_h as u32);
            let top = slab.bottom() + (z.title * 0.5).round() as i32;
            (cover, slab, cx, cw, top, 6, cx, cw)
        };

    // Portrait: the last line of the title is at a constant position above
    // the band. The cover is in the centre of the room between the slab
    // and the title, so a short title leaves no hole.
    let title_base = (band.y - (z.title * 0.6).round() as i32) as f32;
    let portrait_title = d.portrait.then(|| {
        let room = title_base - (slab_box.bottom() + cover.h as i32 + 2 * gap) as f32;
        title_box(&s.title, title_w, room, title_lines, z.title * 3.4, z.title)
    });
    if let Some(f) = &portrait_title {
        let top = (title_base - block_height(f, 0.9)) as i32;
        cover.y = slab_box.bottom() + (top - slab_box.bottom() - cover.h as i32) / 2;
    }
    d.art_or_title(s.art.as_ref(), cover, slab_ink, &cover_title(s));
    d.canvas.outline(cover, line as u32, INK);
    d.canvas.fill(slab_box, slab_ink);
    let first = slab_box.y as f32 + ((z.small * 2.0).round() + slab_style.cap_height()) / 2.0;
    for (i, t) in slab.iter().enumerate() {
        d.line(
            slab_style,
            t,
            slab_box.x + pad,
            slab_box.w as i32 - 2 * pad,
            first + (i as i32 * slab_step) as f32,
            Align::Left,
            text_on(slab_ink),
        );
    }

    if let Some(f) = &portrait_title {
        // The credits are beside the cover, from its top. The second one
        // shows only if the two are not higher than the cover.
        let mut list = fit_credits(&z, &all, all.len(), credit_w);
        let height = |list: &[Credit]| {
            list.iter().map(Credit::height).sum::<f32>()
                + (list.len().max(1) - 1) as f32 * rules.between()
        };
        if height(&list) > cover.h as f32 {
            list.truncate(1);
        }
        let mut top = cover.y as f32;
        for (i, c) in list.iter().enumerate() {
            if i > 0 {
                let y = top as i32 + pad;
                d.canvas
                    .fill(Rect::new(credit_x, y, credit_w as u32, line as u32), INK);
                top += (2 * pad + line) as f32;
            }
            top = c.draw(d, credit_x, credit_w, top);
        }
        d.lines_up(f, title_x, title_w, title_base, 0.9, Align::Left, INK);
        return;
    }

    // Landscape: the credits are at the foot of the column, under a heavy
    // rule, with the last baseline on the bottom edge of the cover. The
    // second credit shows only if the title keeps its letters.
    let bottom = cover.bottom() as f32;
    let (list, f) = column_fit(&z, s, title_w, bottom - title_top as f32, title_lines);
    d.lines(
        &f,
        title_x,
        title_w,
        title_top as f32,
        0.9,
        Align::Left,
        INK,
    );
    if list.is_empty() {
        return;
    }
    let mut top = bottom - rules.block(&list);
    d.canvas.fill(
        Rect::new(credit_x, top.round() as i32, credit_w as u32, heavy as u32),
        INK,
    );
    top += (heavy + pad) as f32;
    for (i, c) in list.iter().enumerate() {
        if i > 0 {
            let y = top.round() as i32 + pad;
            d.canvas
                .fill(Rect::new(credit_x, y, credit_w as u32, line as u32), INK);
            top += (2 * pad + line) as f32;
        }
        top = c.draw(d, credit_x, credit_w, top);
    }
}

// ------------------------------------------------------------------- Ticket

/// The stub of the ticket: a label, a very large figure and a small line.
fn stub_words(s: &Spoken) -> (String, String, Option<String>) {
    match (number(&s.episode), date(s)) {
        (Some(n), when) => (
            "EPISODE".into(),
            n,
            when.map(|(dd, mm, _)| format!("{dd} {}", caps(&mm[..3]))),
        ),
        (None, Some((dd, mm, yy))) => (caps(mm), dd.to_string(), Some(yy)),
        (None, None) => ("PODCAST".into(), "ADMIT ONE".into(), None),
    }
}

/// The sides of the show art that the ticket tries, as a part of the
/// height of the main part (in portrait, of its width).
const ART_SIDES: [f32; 4] = [0.46, 0.40, 0.34, 0.28];

/// With a title of this part of the usual title size, the show art keeps
/// its size.
const TITLE_LARGE: f32 = 1.45;

/// The art becomes smaller if the title then has this part of its size
/// or more.
const ART_GIVES: f32 = 1.1;

/// The largest name of the show in the ticket, as a part of the size of
/// the title of the episode.
const SHOW_OF_TITLE: f32 = 0.75;

/// The largest size of the name of the show beside a fitted title. The
/// title of the episode is the hero: the show is smaller.
fn show_most(z: &Sizes, title: &Fitted) -> f32 {
    (title.style.px * SHOW_OF_TITLE).clamp(z.title_min, z.title * 1.8)
}

/// An admission ticket for one episode. The stub has the number.
pub(crate) fn ticket(d: &mut Draw, s: &Spoken) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = ink_of(s, Colour::Yellow);
    let ground = if ground == PAPER {
        Colour::Yellow
    } else {
        ground
    };
    d.canvas.fill(Rect::new(0, 0, w as u32, h as u32), ground);
    let t = Rect::new(m, m, (w - 2 * m) as u32, (h - 2 * m) as u32);
    let line = (z.small / 6.0).round().max(2.0) as i32;
    d.canvas.fill(t, PAPER);
    d.canvas.outline(t, line as u32, INK);
    let pad = (m as f32 * 0.7).round() as i32;
    let gap = (z.small * 0.8).round() as i32;
    let small = Style::new(Font::Bold, z.small);
    let small_cap = small.cap_height();
    let (label, big, under) = stub_words(s);
    let no_number = big.contains(' ');

    // The perforation, and the boxes of the stub and of the main part.
    let (dash, step) = (line, (line as f32 * 4.2).round() as i32);
    let (stub, main) = if d.portrait {
        let perf = t.y + (t.h as f32 * 0.27).round() as i32;
        for x in (t.x + pad..t.right() - pad).step_by(step as usize) {
            d.canvas.fill(
                Rect::new(x, perf - dash / 2, (dash as f32 * 2.3) as u32, dash as u32),
                INK,
            );
        }
        let iw = t.w as i32 - 2 * pad;
        (
            Rect::new(
                t.x + pad,
                t.y + pad,
                iw as u32,
                (perf - 2 * pad - t.y) as u32,
            ),
            Rect::new(
                t.x + pad,
                perf + pad,
                iw as u32,
                (t.bottom() - 2 * pad - perf) as u32,
            ),
        )
    } else {
        let perf = t.x + (t.w as f32 * 0.27).round() as i32;
        for y in (t.y + pad..t.bottom() - pad).step_by(step as usize) {
            d.canvas.fill(
                Rect::new(perf - dash / 2, y, dash as u32, (dash as f32 * 2.3) as u32),
                INK,
            );
        }
        let ih = t.h as i32 - 2 * pad;
        (
            Rect::new(
                t.x + pad,
                t.y + pad,
                (perf - 2 * pad - t.x) as u32,
                ih as u32,
            ),
            Rect::new(
                perf + pad,
                t.y + pad,
                (t.right() - 2 * pad - perf) as u32,
                ih as u32,
            ),
        )
    };
    let (sx, sw) = (stub.x, stub.w as i32);
    let figure = |d: &mut Draw, top: f32, base: f32| {
        let room = base - top;
        let cap = display(100.0).cap_height() / 100.0;
        let lines = if no_number { 2 } else { 1 };
        let f = fit_box(
            display(room / cap / lines as f32),
            &big,
            (sw - 4) as f32,
            room,
            lines,
            0.9,
            z.title_min,
        );
        // The figure is in the centre of its room.
        let free = room - block_height(&f, 0.9);
        d.lines_up(&f, sx, sw, base - free / 2.0, 0.9, Align::Centre, INK);
    };

    if d.portrait {
        // The stub: the label and the small line in one row, and the
        // figure below.
        let base = stub.y as f32 + small_cap;
        let under_w = under
            .as_ref()
            .map_or(0.0, |u| text::width(small.tracked(TIGHT), u) + z.small);
        let (ls, lt) = spaced(Font::Bold, z.small, &label, sw as f32 - under_w);
        d.line(ls, &lt, sx, sw, base, Align::Left, INK);
        if let Some(u) = &under {
            let us = small.tracked(TIGHT);
            let uw = line_width(us, u).ceil() as i32;
            d.line(us, u, sx + sw - uw, uw + 8, base, Align::Left, INK);
        }
        figure(d, base + gap as f32, stub.bottom() as f32);
    } else {
        // The stub: the label, the figure, a rule, the small line, and
        // ADMIT ONE at the foot.
        let (ls, lt) = spaced(Font::Bold, z.small, &label, sw as f32);
        let label_base = stub.y as f32 + small_cap;
        d.line(ls, &lt, sx, sw, label_base, Align::Centre, INK);
        let foot_base = stub.bottom() as f32;
        let mut y = foot_base;
        if !no_number {
            let (fs, ft) = spaced(Font::Bold, z.small, "ADMIT ONE", sw as f32);
            d.line(fs, &ft, sx, sw, foot_base, Align::Centre, INK);
            y -= small_cap + z.small * 1.1;
        }
        if let Some(u) = &under {
            let (us, ut) = spaced(Font::Bold, z.small, u, sw as f32);
            d.line(us, &ut, sx, sw, y, Align::Centre, INK);
            y -= small_cap + z.small * 0.7;
        }
        let rule = y.round() as i32 - line;
        d.canvas
            .fill(Rect::new(sx, rule, sw as u32, line as u32), INK);
        figure(d, label_base + gap as f32, rule as f32 - gap as f32);
    }

    // The main part: the show art, the show beside it, the title of the
    // episode below, and the foot line under a rule.
    let (mx, mw) = (main.x, main.w as i32);
    let foot_base = main.bottom() as f32;
    foot_line(
        d,
        s,
        |track, _| Style::new(Font::Bold, z.small).tracked(track),
        z.small,
        mx,
        mw,
        foot_base,
        INK,
    );
    let rule = (foot_base - small_cap - z.small * 0.7).round() as i32 - line;
    d.canvas
        .fill(Rect::new(mx, rule, mw as u32, line as u32), INK);

    // The title of the episode is the hero. The show art is large if the
    // title is then complete and large. For a longer title, the art gives
    // its room to the title.
    let after_art = (z.title * 0.55).round() as i32;
    let most = z.title * 3.2;
    let full = if d.portrait { mw } else { main.h as i32 } as f32;
    let fitted = ART_SIDES.map(|part| {
        let side = (full * part * if d.portrait { 0.96 } else { 1.0 }).round() as i32;
        let room = (rule - gap - main.y - side - after_art) as f32;
        (side, title_box(&s.title, mw, room, 5, most, z.title))
    });
    let large = |f: &Fitted| !cut(f) && f.style.px >= z.title * TITLE_LARGE;
    let best = fitted.iter().map(|(_, f)| f.style.px).fold(0.0, f32::max);
    let mut pick = fitted
        .iter()
        .position(|(_, f)| large(f))
        .or(fitted.iter().position(|(_, f)| f.style.px >= best))
        .expect("one size");
    // The title takes more room from the art if it then becomes larger.
    while let Some((_, next)) = fitted.get(pick + 1)
        && !cut(next)
        && next.style.px >= fitted[pick].1.style.px * ART_GIVES
    {
        pick += 1;
    }
    let (side, f) = fitted[pick].clone();
    // In portrait, the last line of the title is at a constant position
    // above the rule, and the show art is in the centre of the room above
    // it, so a short title leaves no hole.
    let mut art = Rect::new(mx, main.y, side as u32, side as u32);
    if d.portrait {
        let base = (rule - gap) as f32;
        let top = d.lines_up(&f, mx, mw, base, 0.9, Align::Left, INK);
        art.y = main.y + (top as i32 - after_art - side - main.y).max(0) / 2;
    } else {
        let top = art.bottom() + after_art;
        d.lines(&f, mx, mw, top as f32, 0.9, Align::Left, INK);
    }
    d.art_or_title(s.art.as_ref(), art, ground, &cover_title(s));
    d.canvas.outline(art, line as u32, INK);
    if let Some(show) = clean(&s.by) {
        let x = art.right() + gap;
        let cw = main.right() - x;
        let most = show_most(&z, &f);
        let one = title_box(&show, cw, side as f32, 3, most, z.title_min);
        // A name of two words or more on one line leaves a hole beside
        // the art. It gets two lines if it keeps its size.
        let two = (one.lines.len() == 1)
            .then(|| stacked_fit(&show, 2, cw, side as f32, most, one.style.px * 0.95))
            .flatten();
        let f = two.unwrap_or(one);
        d.lines(&f, x, cw, art.y as f32, 0.9, Align::Left, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Orientation;
    use crate::nowplaying::ArtTone;
    use crate::spoken::{Layout, render};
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

    fn sizes(p: &PanelProfile) -> Sizes {
        let short = p.width.min(p.height) as f32;
        Sizes::new(short, |mm| mm * p.ppi() / 25.4)
    }

    fn book(title: &str) -> Spoken {
        Spoken {
            kind: Kind::Audiobook,
            title: title.into(),
            by: Some("Imogen Hale".into()),
            narrator: Some("Tomás Reyes".into()),
            series: Some("Harbour Tales".into()),
            part: Some("2".into()),
            episode: None,
            published: None,
            publisher: None,
            art: None,
            service: "Audiobookshelf".into(),
            paused: false,
            due: None,
            shelf: Vec::new(),
        }
    }

    fn episode(title: &str) -> Spoken {
        Spoken {
            kind: Kind::Podcast,
            title: title.into(),
            by: Some("Fen Radio".into()),
            narrator: None,
            series: None,
            part: None,
            episode: Some("48".into()),
            published: Some("2026-12-18".into()),
            publisher: Some("Marsh House Audio".into()),
            art: None,
            service: "Spotify".into(),
            paused: false,
            due: None,
            shelf: Vec::new(),
        }
    }

    const LONG_BOOK: &str = "The Cartographer of Unfinished Coastlines and Other Stories";
    const LONG_EPISODE: &str = "What the Eel Catchers Knew About the Winter Floods";

    #[test]
    fn the_two_layouts_draw_on_each_small_panel() {
        let art = RgbImage::from_pixel(200, 200, Rgb([30, 150, 60]));
        for p in panels() {
            for art in [None, Some(art.clone())] {
                for mut s in [
                    book("The Salt Road"),
                    book(LONG_BOOK),
                    episode("The Eel Catchers"),
                    episode(LONG_EPISODE),
                ] {
                    s.art = art.clone();
                    for paused in [false, true] {
                        s.paused = paused;
                        for layout in [Layout::Listing, Layout::Ticket, Layout::Shelf] {
                            for o in [Orientation::Landscape, Orientation::Portrait] {
                                let f = render(&s, layout, &p, o, ArtTone::default());
                                assert_eq!((f.width(), f.height()), (p.width, p.height));
                            }
                        }
                    }
                }
            }
        }
    }

    /// The height of the landscape column from the top of the title to the
    /// bottom edge of the cover, for an item with a slab of `lines` lines.
    fn column(p: &PanelProfile, z: &Sizes, lines: i32) -> (i32, f32) {
        let (w, h) = (p.width as i32, p.height as i32);
        let (side, _, cw) = landscape(w, h, z.margin);
        let slab_h = (z.small * 2.0).round() as i32 + (lines - 1) * (z.small * 1.35).round() as i32;
        let title_top = slab_h + (z.title * 0.5).round() as i32;
        (cw, (side - title_top) as f32)
    }

    #[test]
    fn the_title_of_the_listing_is_the_hero() {
        for p in panels() {
            let z = sizes(&p);
            for (usual, long) in [
                (book("The Salt Road"), book(LONG_BOOK)),
                (episode("The Eel Catchers"), episode(LONG_EPISODE)),
            ] {
                let (cw, height) = column(&p, &z, 2);
                // A usual title has all its letters, a size that is much
                // more than the smallest size, and one credit or more.
                let (list, f) = column_fit(&z, &usual, cw, height, 6);
                assert!(!cut(&f), "{}: {}", p.id, usual.title);
                assert!(f.style.px >= z.title * 1.3, "{}: {}", p.id, f.style.px);
                assert!(!list.is_empty(), "{}: {}", p.id, usual.title);
                // The title and the credits are not higher than the column.
                let r = Rules::new(&z);
                let used = block_height(&f, 0.9) + r.gap as f32 + r.block(&list);
                assert!(used <= height + 0.5, "{}: {used} of {height}", p.id);
                // A long title keeps its letters: the credits go away.
                let (list, f) = column_fit(&z, &long, cw, height, 6);
                assert!(!cut(&f), "{}: {}", p.id, long.title);
                let used = block_height(&f, 0.9) + r.gap as f32 + r.block(&list);
                assert!(used <= height + 0.5, "{}: {used} of {height}", p.id);
                for line in &f.lines {
                    assert!(text::width(f.style, line) <= cw as f32);
                }
            }
        }
    }

    #[test]
    fn a_short_title_uses_the_room_of_its_column() {
        // An item with one credit: the title has no hole below it. It is
        // at the limit of the width, of the height or of the size.
        for p in panels() {
            let z = sizes(&p);
            let r = Rules::new(&z);
            let mut b = book("The Salt Road");
            b.narrator = None;
            b.series = None;
            let mut e = episode("The Eel Catchers");
            e.publisher = None;
            e.episode = None;
            for s in [b, e] {
                let (cw, height) = column(&p, &z, 1);
                let (list, f) = column_fit(&z, &s, cw, height, 6);
                assert_eq!(list.len(), 1, "{}: {}", p.id, s.title);
                let widest = f
                    .lines
                    .iter()
                    .map(|l| text::width(f.style, l))
                    .fold(0.0, f32::max);
                let spare = height - r.block(&list) - r.gap as f32 - block_height(&f, 0.9);
                let at_width = widest >= (cw - 4) as f32 * 0.9;
                let at_height = spare < f.style.px * 0.9;
                let at_size = f.style.px >= z.title * TITLE_GROWS * 0.94;
                assert!(
                    at_width || at_height || at_size,
                    "{}: {} px, {widest} of {cw}, spare {spare}",
                    p.id,
                    f.style.px
                );
                // The title is never higher than its room, and no line is
                // wider than the column.
                assert!(spare >= -0.5, "{}: spare {spare}", p.id);
                assert!(widest <= (cw - 4) as f32 + 0.5, "{}: {widest}", p.id);
                // The room has no hole of a full title line, if the title
                // has a word for one more line.
                let words = s.title.split_whitespace().count();
                if words > f.lines.len() {
                    assert!(
                        spare < f.style.px * 1.75,
                        "{}: spare {spare} at {} px",
                        p.id,
                        f.style.px
                    );
                }
            }
        }
    }

    #[test]
    fn a_stacked_title_has_its_lines_and_fits() {
        assert_eq!(
            stacked("The Salt Road", 3).unwrap(),
            ["THE", "SALT", "ROAD"]
        );
        assert_eq!(stacked("Fen Radio", 2).unwrap(), ["FEN", "RADIO"]);
        // The widest line is as narrow as it can be.
        assert_eq!(
            stacked("The Eel Catchers", 2).unwrap(),
            ["THE EEL", "CATCHERS"]
        );
        // One word does not go on two lines.
        assert!(stacked("Serial", 2).is_none());
        let f = stacked_fit("The Salt Road", 3, 200, 300.0, 120.0, 20.0).unwrap();
        for l in &f.lines {
            assert!(text::width(f.style, l) <= 196.0);
        }
        assert!(block_height(&f, 0.9) <= 300.0);
        // No room for the smallest size.
        assert!(stacked_fit("The Salt Road", 3, 200, 30.0, 120.0, 20.0).is_none());
    }

    #[test]
    fn the_show_of_a_ticket_is_smaller_than_the_title() {
        for p in panels() {
            let z = sizes(&p);
            for px in [z.title, z.title * 1.5, z.title * 2.6, z.title * 3.2] {
                let title = Fitted {
                    style: display(px),
                    lines: vec!["THE EEL CATCHERS".into()],
                };
                let most = show_most(&z, &title);
                assert!(most <= (px * SHOW_OF_TITLE).max(z.title_min), "{}", p.id);
                assert!(most < px, "{}: {most} of {px}", p.id);
                assert!(most >= z.title_min, "{}", p.id);
            }
        }
    }

    #[test]
    fn a_narrow_slab_has_two_lines_and_keeps_the_number() {
        let b = book("The Salt Road");
        for p in panels() {
            let z = sizes(&p);
            let style = slab_style(&z);
            let (w, h) = (p.width as i32, p.height as i32);
            let cw = landscape(w, h, z.margin).2;
            let lines = slab_lines(&b, style, slab_room(&z, cw), slab_is_narrow(&z, cw));
            // The series and the part have all their letters.
            assert_eq!(
                lines.concat().replace(" · ", ""),
                "HARBOUR TALESPART 2",
                "{}",
                p.id
            );
            for line in &lines {
                assert!(text::width(style, line) <= slab_room(&z, cw), "{}", p.id);
            }
            // Portrait: across the panel, on one line or on two.
            let full = h - 2 * z.margin;
            let lines = slab_lines(&b, style, slab_room(&z, full), slab_is_narrow(&z, full));
            assert_eq!(
                lines.concat().replace(" · ", ""),
                "HARBOUR TALESPART 2",
                "{}",
                p.id
            );
            for line in &lines {
                assert!(text::width(style, line) <= slab_room(&z, full), "{}", p.id);
            }
        }
        // A series name that is too long loses its end. The number stays.
        let p = PanelProfile::by_id("inky-impression-57-7colour").unwrap();
        let z = sizes(&p);
        let mut long = book("The Salt Road");
        long.series = Some("The Chronicles of the Outer Harbour Lights".into());
        let lines = slab_lines(&long, slab_style(&z), 170.0, true);
        assert!(lines[0].ends_with('…'));
        assert_eq!(lines[1], "PART 2");
        // A book with no series has no text in the slab.
        long.series = None;
        assert!(slab_lines(&long, slab_style(&z), 170.0, true).is_empty());
    }

    #[test]
    fn the_service_keeps_its_letters_in_the_foot() {
        for p in panels() {
            let z = sizes(&p);
            let (w, h) = (p.width as i32, p.height as i32);
            for full in [w - 2 * z.margin, h - 2 * z.margin] {
                for paused in [false, true] {
                    let mut b = book("The Salt Road");
                    b.paused = paused;
                    let cap = (band_height(w, h) as f32 * 0.38).round();
                    let ((_, word), (_, service)) = foot_fit(
                        &b,
                        |track, scale| display_cap(cap * scale).tracked(track.min(0.04)),
                        z.small,
                        full,
                    );
                    assert_eq!(service, "AUDIOBOOKSHELF", "{} {full}", p.id);
                    assert_eq!(word.contains("PAUSED"), paused, "{} {full}", p.id);
                    // In landscape, the kind of item shows too.
                    if full == w - 2 * z.margin {
                        assert!(word.contains("AUDIOBOOK"), "{} {full}", p.id);
                    }
                }
            }
        }
    }

    #[test]
    fn the_stub_shows_the_number_or_the_date() {
        let mut e = episode("The Eel Catchers");
        assert_eq!(
            stub_words(&e),
            ("EPISODE".into(), "48".into(), Some("18 DEC".into()))
        );
        e.episode = None;
        assert_eq!(
            stub_words(&e),
            ("DECEMBER".into(), "18".into(), Some("2026".into()))
        );
        e.published = None;
        assert_eq!(stub_words(&e), ("PODCAST".into(), "ADMIT ONE".into(), None));
    }
}

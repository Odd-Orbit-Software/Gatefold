//! Now-playing scenes for the spoken word: audiobooks and podcast episodes.
//!
//! Three layouts, each in landscape and portrait:
//!
//! - **Listing**: a radio-guide listing. White stock, the cover at the left,
//!   one slab of the cover ink with the series (or the show), the title in
//!   large condensed capitals and the credits under black rules. Audiobooks
//!   and podcasts both use it.
//! - **Shelf**: the book is out of its shelf, in front of a row of other
//!   books from the same library. The words OFF THE SHELF are behind the
//!   row. Audiobooks only.
//! - **Ticket**: an admission ticket. The stub has the episode number (or
//!   the date) very large. Podcasts only, because the show art is the same
//!   for each episode, so the episode must be the news.
//!
//! The rules of the music layouts apply: no account names, no grey, constant
//! slots, states in words, text as solid pixels at 28 px or more. Gatefold
//! does not guess a missing credit: the slot stays empty or shows a plain
//! word.

use gatefold_panel::{Colour, IndexedFrame, PanelProfile};
use image::RgbImage;

use crate::Orientation;
use crate::canvas::{Canvas, Rect};
use crate::ink::{self, text_on};
use crate::nowplaying::{Align, ArtTone, Draw};
use crate::text::{Font, Style, caps, fit_box, fit_line, shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Audiobook,
    Podcast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Listing,
    Shelf,
    Ticket,
    Library,
    Paperback,
    OpenBook,
    OnAir,
    ArchiveTape,
}

/// One other book from the same library: the text for a spine on the shelf.
#[derive(Clone, Debug)]
pub struct Neighbour {
    pub title: String,
    pub author: Option<String>,
}

/// One audiobook or episode, as the scenes show it. Each `Option` is a value
/// that the service can leave out.
#[derive(Clone, Debug)]
pub struct Spoken {
    pub kind: Kind,
    /// The book title, or the episode title.
    pub title: String,
    /// The author of the book, or the name of the show.
    pub by: Option<String>,
    pub narrator: Option<String>,
    pub series: Option<String>,
    /// The position in the series: "2".
    pub part: Option<String>,
    /// The episode number: "48".
    pub episode: Option<String>,
    /// The release date: YYYY-MM-DD.
    pub published: Option<String>,
    /// The publisher or author of the show.
    pub publisher: Option<String>,
    pub art: Option<RgbImage>,
    /// The service name. Never an account name.
    pub service: String,
    pub paused: bool,
    /// A date one week from today, for the stamp on the library card:
    /// "27 DEC 2026". The Library book layout shows it as decoration.
    pub due: Option<String>,
    /// Other books from the same library, for the spines of the Shelf
    /// layout. Empty if the service gives no list.
    pub shelf: Vec<Neighbour>,
}

/// Draw the scene and return the frame in panel coordinates. Shelf is for
/// books and Ticket is for episodes: the other kind gets the Listing.
pub fn render(
    s: &Spoken,
    layout: Layout,
    profile: &PanelProfile,
    orientation: Orientation,
    tone: ArtTone,
) -> IndexedFrame {
    let (w, h) = orientation.view_size(profile);
    let mut d = Draw {
        canvas: Canvas::new(w, h, Colour::White),
        profile,
        tone,
        portrait: matches!(orientation, Orientation::Portrait),
    };
    if crate::is_small(profile) {
        // A small panel has the Listing for each kind, and the Ticket for
        // an episode.
        match (layout, s.kind) {
            (Layout::Ticket, Kind::Podcast) => crate::small_spoken::ticket(&mut d, s),
            (Layout::Shelf, Kind::Audiobook) => crate::small_books::shelf(&mut d, s),
            (Layout::Library, Kind::Audiobook) => crate::small_books::library(&mut d, s),
            (Layout::Paperback, Kind::Audiobook) => crate::small_books::paperback(&mut d, s),
            (Layout::OpenBook, Kind::Audiobook) => crate::small_books::open_book(&mut d, s),
            (Layout::OnAir, Kind::Podcast) => crate::small_shows::on_air(&mut d, s),
            (Layout::ArchiveTape, Kind::Podcast) => crate::small_shows::archive_tape(&mut d, s),
            _ => crate::small_spoken::listing(&mut d, s),
        }
        return d.canvas.into_frame(orientation);
    }
    match (layout, s.kind) {
        (Layout::Shelf, Kind::Audiobook) => shelf(&mut d, s),
        (Layout::Ticket, Kind::Podcast) => ticket(&mut d, s),
        (Layout::Library, Kind::Audiobook) => crate::book::library(&mut d, s),
        (Layout::Paperback, Kind::Audiobook) => crate::book::paperback(&mut d, s),
        (Layout::OpenBook, Kind::Audiobook) => crate::book::open_book(&mut d, s),
        (Layout::OnAir, Kind::Podcast) => crate::broadcast::on_air(&mut d, s),
        (Layout::ArchiveTape, Kind::Podcast) => crate::broadcast::archive_tape(&mut d, s),
        _ => listing(&mut d, s),
    }
    d.canvas.into_frame(orientation)
}

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn label() -> Style {
    Style::new(Font::Bold, 32.0).tracked(0.2)
}

pub(crate) fn ink_of(s: &Spoken, fallback: Colour) -> Colour {
    s.art.as_ref().and_then(ink::main_ink).unwrap_or(fallback)
}

pub(crate) fn clean(v: &Option<String>) -> Option<String> {
    v.as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// (day, month name, year) from YYYY-MM-DD.
pub(crate) fn date(s: &Spoken) -> Option<(u32, &'static str, String)> {
    let p = clean(&s.published)?;
    let mut it = p.split('-');
    let y = it.next()?.to_string();
    let m: usize = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    let month = *MONTHS.get(m.checked_sub(1)?)?;
    (1..=31).contains(&d).then_some((d, month, y))
}

/// "48" from "48", "Episode 48" or "48.0". Anything else as it is.
pub(crate) fn number(v: &Option<String>) -> Option<String> {
    let v = clean(v)?;
    let digits = v.trim_start_matches(|c: char| !c.is_ascii_digit());
    let digits = digits.strip_suffix(".0").unwrap_or(digits);
    Some(if digits.is_empty() {
        v
    } else {
        digits.to_string()
    })
}

/// The publisher, when it is not the show name again.
pub(crate) fn publisher(s: &Spoken) -> Option<String> {
    clean(&s.publisher).filter(|p| Some(p.to_lowercase()) != clean(&s.by).map(|b| b.to_lowercase()))
}

/// The state word for the foot of a scene.
/// The words on a typeset cover: the book, or the show.
pub(crate) fn cover_title(s: &Spoken) -> String {
    match s.kind {
        Kind::Audiobook => s.title.clone(),
        Kind::Podcast => clean(&s.by).unwrap_or_else(|| s.title.clone()),
    }
}

pub(crate) fn kind_word(s: &Spoken) -> String {
    let k = match s.kind {
        Kind::Audiobook => "AUDIOBOOK",
        Kind::Podcast => "PODCAST",
    };
    if s.paused {
        format!("{k} · PAUSED")
    } else {
        k.to_string()
    }
}

// The drawing helpers take a position, a size, an alignment and a colour.
#[allow(clippy::too_many_arguments)]
impl Draw<'_> {
    /// A small label and a name under it. The top of the label capitals is
    /// at `top`. Returns the baseline of the last line of the name.
    fn credit(
        &mut self,
        what: &str,
        name: &str,
        x: i32,
        w: i32,
        top: f32,
        px: f32,
        lines: usize,
        c: Colour,
    ) -> f32 {
        let l = label();
        let base = top + l.cap_height();
        let (ls, lt) = fit_line(l, what, w as f32, 28.0);
        self.line(ls, &lt, x, w, base, Align::Left, c);
        let f = fit_box(
            Style::new(Font::Bold, px),
            name,
            w as f32,
            px * 1.05 * lines as f32,
            lines,
            1.05,
            34.0,
        );
        self.lines(&f, x, w, base + 22.0, 1.05, Align::Left, c)
    }

    /// Text that reads from top to bottom, as on the spine of a book. The
    /// text starts at (x, y) and runs `len` px down in a column `thick` px
    /// wide. The capitals are centred in the column.
    pub(crate) fn spine_text(
        &mut self,
        style: Style,
        text: &str,
        x: i32,
        y: i32,
        len: i32,
        thick: i32,
        c: Colour,
    ) {
        let (style, text) = fit_line(style, text, len as f32, 40.0);
        self.spine_run(style, &text, x, y, len, thick, c);
    }

    /// One line of capitals that is made taller: the line fills `w`, and
    /// the capitals go from `top` down `cap` px. The letters become narrow
    /// for their height, as on a poster.
    pub(crate) fn tall_line(
        &mut self,
        style: Style,
        text: &str,
        x: i32,
        w: i32,
        top: i32,
        cap: i32,
        c: Colour,
    ) {
        let (style, text) = fit_line(style, text, w as f32, 60.0);
        let run = shape(style, &text);
        let h = style.cap_height().ceil().max(1.0) as i32;
        let mut strip = Canvas::new(w.max(1) as u32, h as u32 + 8, Colour::White);
        run.draw(
            &mut strip,
            (w as f32 - run.width) / 2.0,
            h as f32,
            Colour::Black,
        );
        for v in 0..cap {
            let sv = v * h / cap.max(1);
            for u in 0..w {
                if strip.get(u, sv) == Some(Colour::Black.code()) {
                    self.canvas.set(x + u, top + v, c);
                }
            }
        }
    }

    /// Lines of capitals that are made taller by `stretch`, with `gap` px
    /// between the lines. Returns the bottom of the last line.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tall_block(
        &mut self,
        f: &crate::text::Fitted,
        x: i32,
        w: i32,
        top: i32,
        stretch: f32,
        gap: i32,
        a: Align,
        c: Colour,
    ) -> i32 {
        let h = f.style.cap_height().ceil().max(1.0) as i32;
        let cap = (h as f32 * stretch) as i32;
        let mut y = top;
        for line in &f.lines {
            let run = shape(f.style, line);
            let mut strip = Canvas::new(w.max(1) as u32, h as u32 + 8, Colour::White);
            let off = match a {
                Align::Left => 0.0,
                Align::Centre => (w as f32 - run.width) / 2.0,
                Align::Right => w as f32 - run.width,
            };
            run.draw(&mut strip, off, h as f32, Colour::Black);
            for v in 0..cap {
                let sv = v * h / cap.max(1);
                for u in 0..w {
                    if strip.get(u, sv) == Some(Colour::Black.code()) {
                        self.canvas.set(x + u, y + v, c);
                    }
                }
            }
            y += cap + gap;
        }
        y - gap
    }

    /// As `spine_text`, but the text keeps its size. Text that is too long
    /// is cut at `len`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spine_run(
        &mut self,
        style: Style,
        text: &str,
        x: i32,
        y: i32,
        len: i32,
        thick: i32,
        c: Colour,
    ) {
        let run = shape(style, text);
        // Draw on a strip in black on white, then turn it a quarter turn.
        let mut strip = Canvas::new(len.max(1) as u32, thick.max(1) as u32, Colour::White);
        let base = (thick as f32 + style.cap_height()) / 2.0;
        run.draw(&mut strip, 0.0, base, Colour::Black);
        for u in 0..len {
            for v in 0..thick {
                if strip.get(u, v) == Some(Colour::Black.code()) {
                    self.canvas.set(x + (thick - 1 - v), y + u, c);
                }
            }
        }
    }
}

/// Split a title into two lines of near equal length, at a space.
fn halves(t: &str) -> (String, String) {
    let words: Vec<&str> = t.split(' ').collect();
    let total = t.len();
    let mut best = (usize::MAX, 1);
    for i in 1..words.len() {
        let left = words[..i].join(" ").len();
        let d = left.abs_diff(total - left);
        if d < best.0 {
            best = (d, i);
        }
    }
    if words.len() < 2 {
        return (t.to_string(), String::new());
    }
    (words[..best.1].join(" "), words[best.1..].join(" "))
}

// ------------------------------------------------------------------ Listing

/// A credit block: the label and the name.
type Credit = Option<(&'static str, String)>;

/// A radio-guide listing for a reading or an episode.
fn listing(d: &mut Draw, s: &Spoken) {
    let m = 60;
    let slab_ink = ink_of(
        s,
        match s.kind {
            Kind::Audiobook => Colour::Red,
            Kind::Podcast => Colour::Blue,
        },
    );
    let slab_ink = if slab_ink == PAPER { INK } else { slab_ink };
    let slab_text = match s.kind {
        Kind::Audiobook => match (clean(&s.series), number(&s.part)) {
            (Some(series), Some(n)) => format!("{series} · PART {n}"),
            (Some(series), None) => series,
            _ => String::new(),
        },
        Kind::Podcast => match (clean(&s.by), number(&s.episode)) {
            (Some(show), Some(n)) => format!("{show} · EPISODE {n}"),
            (Some(show), None) => show,
            (None, Some(n)) => format!("EPISODE {n}"),
            _ => String::new(),
        },
    };
    // Two credit blocks: the larger one first.
    let (first, second): (Credit, Credit) = match s.kind {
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
    let band_h = 180;
    let full = d.w() - 2 * m;

    let (slab, cover, col_x, col_w, title_top, title_h, title_px, title_lines, credits_top) =
        if d.portrait {
            let slab = Rect::new(m, m, full as u32, 96);
            let side = 620;
            let cover = Rect::new(m, slab.bottom() + 40, side, side);
            let col_x = cover.right() + 40;
            (
                slab,
                cover,
                col_x,
                d.w() - m - col_x,
                (cover.bottom() + 70) as f32,
                (d.h() - band_h - 60 - cover.bottom() - 70) as f32,
                200.0,
                3,
                cover.y as f32,
            )
        } else {
            let side = 900;
            let cover = Rect::new(m, m, side, side);
            let col_x = cover.right() + 50;
            let col_w = d.w() - m - col_x;
            let slab = Rect::new(col_x, m, col_w as u32, 96);
            (slab, cover, col_x, col_w, 200.0, 340.0, 160.0, 4, 600.0)
        };

    d.art_or_title(s.art.as_ref(), cover, slab_ink, &cover_title(s));
    d.canvas.outline(cover, 4, INK);
    d.canvas.fill(slab, slab_ink);
    let (st, text) = fit_line(
        Style::new(Font::Bold, 44.0).tracked(0.02),
        &caps(&slab_text),
        (slab.w - 52) as f32,
        30.0,
    );
    let slab_base = slab.y as f32 + (slab.h as f32 + st.cap_height()) / 2.0;
    d.line(
        st,
        &text,
        slab.x + 26,
        slab.w as i32 - 52,
        slab_base,
        Align::Left,
        text_on(slab_ink),
    );

    // The title.
    let (tx, tw) = if d.portrait {
        (m, full)
    } else {
        (col_x, col_w)
    };
    let tf = fit_box(
        Style::new(Font::Display, title_px).tracked(0.005),
        &caps(&s.title),
        tw as f32,
        title_h,
        title_lines,
        0.9,
        64.0,
    );
    d.lines(&tf, tx, tw, title_top, 0.9, Align::Left, INK);

    // The credits, under a heavy rule.
    let mut top = credits_top;
    if !d.portrait {
        d.canvas
            .fill(Rect::new(col_x, top as i32 - 40, col_w as u32, 8), INK);
    }
    if let Some((what, name)) = &first {
        let base = d.credit(what, name, col_x, col_w, top, 76.0, 2, INK);
        top = base + 44.0;
    }
    if let Some((what, name)) = &second {
        d.canvas
            .fill(Rect::new(col_x, top as i32 - 6, col_w as u32, 2), INK);
        d.credit(what, name, col_x, col_w, top + 30.0, 56.0, 2, INK);
    }

    // The foot band.
    let band = Rect::new(0, d.h() - band_h, d.w() as u32, band_h as u32);
    d.canvas.fill(band, INK);
    let kw = Style::new(Font::Display, 72.0).tracked(0.02);
    let base = band.y as f32 + (band_h as f32 + kw.cap_height()) / 2.0;
    d.line(kw, &kind_word(s), m, full, base, Align::Left, PAPER);
    let svc = Style::new(Font::Bold, 34.0).tracked(0.2);
    let (svc, svc_text) = fit_line(svc, &caps(&s.service), full as f32 * 0.45, 28.0);
    d.line(svc, &svc_text, m, full, base, Align::Right, PAPER);
}

// -------------------------------------------------------------------- Shelf

/// The inks of the spines in the row, from the left.
const SPINE_INKS: [Colour; 6] = [
    Colour::Yellow,
    Colour::Red,
    Colour::White,
    Colour::Green,
    Colour::Black,
    Colour::Blue,
];
/// The height of each spine as a part of the tallest spine.
const SPINE_HEIGHTS: [f32; 6] = [0.91, 1.0, 0.94, 0.9, 0.93, 0.91];
/// The bands of each spine: none, one thick band or two thin bands.
const SPINE_BANDS: [u8; 6] = [0, 2, 0, 1, 1, 2];
/// The thickness of the black outline of a book.
const EDGE: i32 = 7;

/// The author for the box at the foot of a spine: the full name, then the
/// first letters with the family name, then the family name only.
fn spine_author(name: &str, width: f32, style: Style) -> (Style, String) {
    let full = caps(name.trim());
    let words: Vec<&str> = full.split_whitespace().collect();
    let mut tries = vec![full.clone()];
    if let [first @ .., last] = words.as_slice()
        && !first.is_empty()
    {
        let letters: Vec<String> = first
            .iter()
            .filter_map(|w| w.chars().next())
            .map(|c| format!("{c}."))
            .collect();
        tries.push(format!("{} {last}", letters.join(" ")));
        tries.push((*last).to_string());
    }
    for t in &tries {
        if shape(style, t).width <= width {
            return (style, t.clone());
        }
    }
    fit_line(style, tries.last().unwrap_or(&full), width, 22.0)
}

/// One spine in the row. `book` gives its title and its author. A spine
/// without a book has bands only.
fn spine(d: &mut Draw, r: Rect, i: usize, book: Option<&Neighbour>) {
    let ink = SPINE_INKS[i % SPINE_INKS.len()];
    let fg = text_on(ink);
    crate::shapes::round_rect(&mut d.canvas, r, 18.0, INK);
    let inner = Rect::new(
        r.x + EDGE,
        r.y + EDGE,
        r.w - 2 * EDGE as u32,
        r.h - 2 * EDGE as u32,
    );
    crate::shapes::round_rect(&mut d.canvas, inner, 11.0, ink);

    let bands = match (SPINE_BANDS[i % SPINE_BANDS.len()], book) {
        (0, None) => 1,
        (b, _) => b,
    };
    let author = book.and_then(|b| clean(&b.author));
    let box_h = 46;
    let box_top = inner.bottom() - 26 - box_h;
    // The bands are in two groups: under the top and above the foot.
    let band_top = inner.y + 84;
    let band_foot = box_top - 62;
    let mut band = |y: i32, t: u32| d.canvas.fill(Rect::new(inner.x, y, inner.w, t), fg);
    match bands {
        1 => {
            band(band_top, 14);
            band(band_foot + 12, 14);
        }
        2 => {
            for y in [band_top, band_top + 18, band_foot, band_foot + 18] {
                band(y, 8);
            }
        }
        _ => {}
    }
    let Some(book) = book else {
        return;
    };

    if let Some(a) = &author {
        let b = Rect::new(inner.x + 5, box_top, inner.w - 10, box_h as u32);
        d.canvas.fill(b, fg);
        let (st, t) = spine_author(a, b.w as f32 - 8.0, Style::new(Font::Display, 30.0));
        let base = b.y as f32 + (b.h as f32 + st.cap_height()) / 2.0;
        d.line(st, &t, b.x, b.w as i32, base, Align::Centre, ink);
    }

    // The title reads down the spine, in the room between the bands.
    let top = if bands > 0 {
        band_top + 50
    } else {
        inner.y + 40
    };
    let foot = match (bands > 0, author.is_some()) {
        (true, _) => band_foot - 24,
        (false, true) => box_top - 30,
        (false, false) => inner.bottom() - 40,
    };
    let len = foot - top;
    let thick = inner.w as i32 - 12;
    let x = inner.x + 6;
    let title = caps(book.title.trim());
    let big = Style::new(Font::Display, 108.0).tracked(0.01);
    let small = big.with_px(48.0);
    let mut down = |st: Style, t: &str, x: i32, thick: i32| {
        let w = shape(st, t).width as i32;
        let y = top + (len - w).max(0) / 2;
        d.spine_run(st, t, x, y, len, thick, fg);
    };
    if shape(big.with_px(40.0), &title).width <= len as f32 {
        let (st, t) = fit_line(big, &title, len as f32, 40.0);
        down(st, &t, x, thick);
    } else {
        // A long title takes two lines. The first line is at the right.
        let (a, b) = halves(&title);
        let half = thick / 2;
        let (sa, ta) = fit_line(small, &a, len as f32, 34.0);
        let (sb, tb) = fit_line(small, &b, len as f32, 34.0);
        let st = if sa.cap_height() < sb.cap_height() {
            sa
        } else {
            sb
        };
        let (_, ta) = fit_line(st, &ta, len as f32, 34.0);
        let (_, tb) = fit_line(st, &tb, len as f32, 34.0);
        down(st, &ta, x + half, half);
        down(st, &tb, x, half);
    }
}

/// The book that plays, seen from the front: the title, the cover, the
/// author, the reader and the series. `r` is the outer edge of the book.
fn front(d: &mut Draw, s: &Spoken, r: Rect) {
    let k = r.w as f32 / 527.0;
    let px = |v: f32| (v * k).round() as i32;
    crate::shapes::round_rect(&mut d.canvas, r, 20.0 * k, INK);
    let inner = Rect::new(
        r.x + EDGE,
        r.y + EDGE,
        r.w - 2 * EDGE as u32,
        r.h - 2 * EDGE as u32,
    );
    crate::shapes::round_rect(&mut d.canvas, inner, 13.0 * k, PAPER);
    // The fold of the spine at the left.
    d.canvas
        .fill(Rect::new(r.x + px(37.0), inner.y, 5, inner.h), INK);

    let x = r.x + px(64.0);
    let w = px(438.0);
    let display = |v: f32| Style::new(Font::Display, v * k).tracked(0.005);

    // From the foot: the series, then a ruled row for each credit.
    let series = match (clean(&s.series), number(&s.part)) {
        (Some(name), Some(n)) => Some(format!("{} · No {n}", caps(&name))),
        (Some(name), None) => Some(caps(&name)),
        _ => None,
    };
    let mut rows: Vec<String> = Vec::new();
    if let Some(a) = clean(&s.by) {
        rows.push(format!("WRITTEN BY {}", caps(&a)));
    }
    if let Some(n) = clean(&s.narrator) {
        rows.push(format!("READ BY {}", caps(&n)));
    }
    let rule = 6;
    let foot = if series.is_some() {
        r.bottom() - px(76.0)
    } else {
        r.bottom() - px(46.0)
    };
    if let Some(line) = &series {
        let (st, t) = fit_line(
            Style::new(Font::Bold, 30.0 * k).tracked(0.08),
            line,
            w as f32,
            28.0,
        );
        let base = foot as f32
            + rule as f32
            + (px(64.0) as f32 - rule as f32) / 2.0
            + st.cap_height() / 2.0
            - 4.0;
        d.line(st, &t, x, w, base, Align::Centre, INK);
    }
    let row_h = px(80.0);
    let rows_top = foot - row_h * rows.len() as i32;
    if !rows.is_empty() {
        d.canvas
            .fill(Rect::new(x, foot, w as u32, rule as u32), INK);
    }
    for (i, text) in rows.iter().enumerate() {
        let y = rows_top + row_h * i as i32;
        d.canvas.fill(Rect::new(x, y, w as u32, rule as u32), INK);
        // A long credit takes two lines.
        let room = (row_h - rule) as f32;
        let f = fit_box(display(56.0), text, w as f32, room - 16.0, 2, 1.2, 28.0);
        let block = crate::text::block_height(&f, 1.2);
        let top = y as f32 + rule as f32 + (room - block) / 2.0 + 2.0;
        d.lines(&f, x, w, top, 1.2, Align::Centre, INK);
    }

    // From the top: the title, then the cover in the room that stays.
    let f = fit_box(
        display(96.0),
        &caps(&s.title),
        w as f32,
        170.0 * k,
        3,
        1.12,
        38.0,
    );
    let last = d.lines(&f, x, w, (r.y + px(52.0)) as f32, 1.12, Align::Centre, INK);
    let art_top = last as i32 + px(36.0);
    let art_foot = if rows.is_empty() && series.is_none() {
        r.bottom() - px(50.0)
    } else {
        rows_top - px(36.0)
    };
    let room_h = (art_foot - art_top).max(40);
    let shape_of = s
        .art
        .as_ref()
        .map_or(1.0, |a| a.width() as f32 / a.height().max(1) as f32);
    let (aw, ah) = if w as f32 / shape_of <= room_h as f32 {
        (w, (w as f32 / shape_of) as i32)
    } else {
        ((room_h as f32 * shape_of) as i32, room_h)
    };
    let art = Rect::new(
        x + (w - aw) / 2,
        art_top + (room_h - ah) / 2,
        aw.max(1) as u32,
        ah.max(1) as u32,
    );
    d.art_or_title(
        s.art.as_ref(),
        art,
        ink_of(s, Colour::Blue),
        &cover_title(s),
    );
    d.canvas.outline(art, 5, INK);
}

/// The book is out of its shelf, in front of a row of other books from the
/// same library. The words OFF THE SHELF are behind the row.
fn shelf(d: &mut Draw, s: &Spoken) {
    let ground = ink_of(s, Colour::Blue);
    let fg = text_on(ground);
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let state = if s.paused { "PAUSED" } else { "NOW LISTENING" };
    let small = Style::new(Font::Bold, 28.0).tracked(0.2);
    let headline = Style::new(Font::Display, 460.0).tracked(0.0);

    // (the margin, the baseline of the labels, the board, the left
    // bookend, the right bookend, the first spine x, the foot of the
    // spines, the tallest spine, the count, the width, the book)
    struct Plan {
        m: i32,
        labels: f32,
        board: Rect,
        ends: Vec<Rect>,
        x: i32,
        tallest: i32,
        count: usize,
        spine_w: i32,
        book: Rect,
    }
    let p = if d.portrait {
        Plan {
            m: 60,
            labels: 64.0,
            board: Rect::new(40, 1480, 1120, 37),
            ends: vec![Rect::new(50, 1068, 40, 432)],
            x: 96,
            tallest: 780,
            count: 4,
            spine_w: 128,
            book: Rect::new(580, 680, 570, 870),
        }
    } else {
        Plan {
            m: 61,
            labels: 59.0,
            board: Rect::new(47, 1053, 1509, 37),
            ends: vec![Rect::new(100, 643, 40, 430), Rect::new(1463, 643, 40, 430)],
            x: 148,
            tallest: 706,
            count: 6,
            spine_w: 136,
            book: Rect::new(923, 296, 527, 847),
        }
    };
    let full = d.w() - 2 * p.m;
    d.line(small, state, p.m, full, p.labels, Align::Left, fg);
    let (st, t) = fit_line(small, &caps(&s.service), full as f32 * 0.55, 28.0);
    d.line(st, &t, p.m, full, p.labels, Align::Right, fg);

    // The headline is behind the books: its lower part is hidden.
    let top = p.labels as i32 + 28;
    if d.portrait {
        d.tall_line(headline, "OFF THE", p.m, full, top, 312, INK);
        let (st, _) = fit_line(headline, "OFF THE", full as f32, 60.0);
        let w = shape(st, "SHELF").width as i32 + 4;
        d.tall_line(st, "SHELF", p.m, w, top + 312 + 36, 312, INK);
    } else {
        d.tall_line(
            headline,
            "OFF THE SHELF",
            p.m - 16,
            full + 32,
            top,
            290,
            INK,
        );
    }

    for e in &p.ends {
        crate::shapes::round_rect(&mut d.canvas, *e, 14.0, INK);
    }
    crate::shapes::round_rect(&mut d.canvas, p.board, 18.0, INK);
    // The spines touch: each one shares an edge with the next one.
    let foot = p.board.y + 4;
    for i in 0..p.count {
        let h = (p.tallest as f32 * SPINE_HEIGHTS[i % SPINE_HEIGHTS.len()]) as i32;
        let r = Rect::new(
            p.x + (p.spine_w - EDGE) * i as i32,
            foot - h,
            p.spine_w as u32,
            h as u32,
        );
        spine(d, r, i, s.shelf.get(i));
    }
    front(d, s, p.book);
}

// ------------------------------------------------------------------- Ticket

/// An admission ticket for one episode. The stub carries the number.
fn ticket(d: &mut Draw, s: &Spoken) {
    let ground = ink_of(s, Colour::Yellow);
    let ground = if ground == PAPER {
        Colour::Yellow
    } else {
        ground
    };
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let show = clean(&s.by);
    let when = date(s);
    let num = number(&s.episode);
    // The stub: a label over a very large figure, then a small line.
    let (stub_label, stub_big, stub_small): (String, String, Option<String>) = match (&num, &when) {
        (Some(n), w) => (
            "EPISODE".into(),
            n.clone(),
            w.as_ref()
                .map(|(dd, mm, _)| format!("{dd} {}", caps(&mm[..3]))),
        ),
        (None, Some((dd, mm, yy))) => (caps(mm), dd.to_string(), Some(yy.clone())),
        (None, None) => ("PODCAST".into(), "ADMIT ONE".into(), None),
    };
    let l = label();
    let display = |px: f32| Style::new(Font::Display, px).tracked(0.005);

    if d.portrait {
        let t = Rect::new(70, 70, 1060, 1460);
        d.canvas.fill(t, PAPER);
        d.canvas.outline(t, 6, INK);
        let perf = 450;
        for x in (t.x + 20..t.right() - 20).step_by(34) {
            d.canvas.fill(Rect::new(x, perf - 4, 18, 8), INK);
        }
        // Stub.
        let x = t.x + 50;
        let w = t.w as i32 - 100;
        d.line(
            l,
            &stub_label,
            x,
            w,
            120.0 + l.cap_height(),
            Align::Left,
            INK,
        );
        if let Some(sm) = &stub_small {
            d.line(l, sm, x, w, 120.0 + l.cap_height(), Align::Right, INK);
        }
        let f = fit_box(display(320.0), &stub_big, w as f32, 260.0, 1, 0.9, 80.0);
        d.lines_up(&f, x, w, (perf - 40) as f32, 0.9, Align::Centre, INK);
        // Main part.
        let art = Rect::new(x, perf + 50, 520, 520);
        d.art_or_title(s.art.as_ref(), art, ground, &cover_title(s));
        d.canvas.outline(art, 4, INK);
        let cx = art.right() + 40;
        let cw = t.right() - 50 - cx;
        let mut base = art.y as f32 - 40.0;
        if let Some(sh) = &show {
            let f = fit_box(display(150.0), &caps(sh), cw as f32, 380.0, 3, 0.9, 48.0);
            base = d.lines(&f, cx, cw, art.y as f32, 0.9, Align::Left, INK);
        }
        if let Some(p) = publisher(s) {
            let f = fit_box(
                Style::new(Font::Bold, 34.0).tracked(0.06),
                &format!("FROM {}", caps(&p)),
                cw as f32,
                90.0,
                2,
                1.2,
                28.0,
            );
            d.lines(&f, cx, cw, base + 40.0, 1.2, Align::Left, INK);
        }
        let tf = fit_box(
            display(170.0),
            &caps(&s.title),
            w as f32,
            370.0,
            3,
            0.9,
            60.0,
        );
        d.lines(&tf, x, w, (art.bottom() + 70) as f32, 0.9, Align::Left, INK);
        let rule_y = t.bottom() - 120;
        d.canvas.fill(Rect::new(x, rule_y, w as u32, 6), INK);
        let fb = (rule_y + 70) as f32;
        d.line(l, &kind_word(s), x, w, fb, Align::Left, INK);
        let (vs, vt) = fit_line(l, &caps(&s.service), w as f32 * 0.45, 28.0);
        d.line(vs, &vt, x, w, fb, Align::Right, INK);
    } else {
        let t = Rect::new(70, 110, 1460, 980);
        d.canvas.fill(t, PAPER);
        d.canvas.outline(t, 6, INK);
        let perf = 468;
        for y in (t.y + 20..t.bottom() - 20).step_by(34) {
            d.canvas.fill(Rect::new(perf, y, 8, 18), INK);
        }
        // Stub.
        let x = t.x + 40;
        let w = perf - 40 - x;
        d.line(
            l,
            &stub_label,
            x,
            w,
            220.0 + l.cap_height(),
            Align::Centre,
            INK,
        );
        let lines = if num.is_none() && when.is_none() {
            2
        } else {
            1
        };
        let f = fit_box(display(440.0), &stub_big, w as f32, 420.0, lines, 0.9, 80.0);
        d.lines_up(&f, x, w, 680.0, 0.9, Align::Centre, INK);
        d.canvas
            .fill(Rect::new(x + 20, 740, (w - 40) as u32, 6), INK);
        if let Some(sm) = &stub_small {
            d.line(l, sm, x, w, 800.0 + l.cap_height(), Align::Centre, INK);
        }
        d.line(
            l,
            "ADMIT ONE",
            x,
            w,
            1000.0 + l.cap_height(),
            Align::Centre,
            INK,
        );
        // Main part.
        let mx = perf + 60;
        let mw = t.right() - 40 - mx;
        let art = Rect::new(mx, t.y + 50, 460, 460);
        d.art_or_title(s.art.as_ref(), art, ground, &cover_title(s));
        d.canvas.outline(art, 4, INK);
        let cx = art.right() + 40;
        let cw = t.right() - 40 - cx;
        let mut base = art.y as f32 - 40.0;
        if let Some(sh) = &show {
            let f = fit_box(display(160.0), &caps(sh), cw as f32, 380.0, 3, 0.9, 48.0);
            base = d.lines(&f, cx, cw, art.y as f32, 0.9, Align::Left, INK);
        }
        if let Some(p) = publisher(s) {
            let f = fit_box(
                Style::new(Font::Bold, 32.0).tracked(0.06),
                &format!("FROM {}", caps(&p)),
                cw as f32,
                84.0,
                2,
                1.2,
                28.0,
            );
            d.lines(&f, cx, cw, base + 40.0, 1.2, Align::Left, INK);
        }
        let tf = fit_box(
            display(180.0),
            &caps(&s.title),
            mw as f32,
            (880 - art.bottom() - 50) as f32,
            2,
            0.9,
            60.0,
        );
        d.lines_up(&tf, mx, mw, 880.0, 0.9, Align::Left, INK);
        d.canvas.fill(Rect::new(mx, 910, mw as u32, 6), INK);
        let fb = 1000.0 + l.cap_height();
        d.line(l, &kind_word(s), mx, mw, fb, Align::Left, INK);
        let (vs, vt) = fit_line(l, &caps(&s.service), mw as f32 * 0.45, 28.0);
        d.line(vs, &vt, mx, mw, fb, Align::Right, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spoken(kind: Kind) -> Spoken {
        Spoken {
            kind,
            title: "The Salt Road".into(),
            by: Some("Imogen Hale".into()),
            narrator: None,
            series: None,
            part: None,
            episode: None,
            published: None,
            publisher: None,
            art: None,
            service: "Audiobookshelf".into(),
            paused: false,
            due: Some("27 DEC 2026".into()),
            shelf: Vec::new(),
        }
    }

    #[test]
    fn numbers_and_dates_read_plainly() {
        assert_eq!(number(&Some("Episode 48".into())).as_deref(), Some("48"));
        assert_eq!(number(&Some("2.0".into())).as_deref(), Some("2"));
        assert_eq!(number(&Some("Bonus".into())).as_deref(), Some("Bonus"));
        let mut s = spoken(Kind::Podcast);
        s.published = Some("2026-12-18".into());
        assert_eq!(date(&s), Some((18, "December", "2026".into())));
        s.published = Some("2026-13-01".into());
        assert_eq!(date(&s), None);
    }

    #[test]
    fn every_layout_draws_with_few_credits() {
        let p = PanelProfile::inky_impression_13();
        for kind in [Kind::Audiobook, Kind::Podcast] {
            for layout in [
                Layout::Listing,
                Layout::Shelf,
                Layout::Ticket,
                Layout::Library,
                Layout::Paperback,
                Layout::OpenBook,
                Layout::OnAir,
                Layout::ArchiveTape,
            ] {
                for o in [Orientation::Landscape, Orientation::Portrait] {
                    let mut s = spoken(kind);
                    s.by = None;
                    s.title = String::new();
                    render(&s, layout, &p, o, ArtTone::default());
                }
            }
        }
    }
}

//! Now-playing scenes for the spoken word: audiobooks and podcast episodes.
//!
//! Three layouts, each in landscape and portrait:
//!
//! - **Listing**: a radio-guide listing. White stock, the cover at the left,
//!   one slab of the cover ink with the series (or the show), the title in
//!   large condensed capitals and the credits under black rules. Audiobooks
//!   and podcasts both use it.
//! - **Shelf**: the book is out of its shelf, cover to the front, with its
//!   spine and its number in the series. Audiobooks only.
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
fn publisher(s: &Spoken) -> Option<String> {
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

fn kind_word(s: &Spoken) -> String {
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
        let run = shape(style, &text);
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

/// Decoration only: the plain spines of the shelf, as (x offset, height).
/// They never carry text, so they never look like real titles.
const SPINES: [(i32, i32); 6] = [
    (0, 760),
    (86, 720),
    (172, 800),
    (258, 690),
    (344, 740),
    (430, 780),
];

fn plain_spines(d: &mut Draw, x: i32, shelf: i32, n: usize, stripe: Colour) {
    for &(dx, h) in SPINES.iter().take(n) {
        let r = Rect::new(x + dx, shelf - h, 74, h as u32);
        d.canvas.fill(r, INK);
        d.canvas.fill(Rect::new(r.x + 10, r.y + 40, 54, 4), stripe);
    }
}

/// The book is out of its shelf, cover to the front, beside its own spine.
fn shelf(d: &mut Draw, s: &Spoken) {
    let ground = ink_of(s, Colour::Green);
    let ground = if ground == PAPER {
        Colour::Green
    } else {
        ground
    };
    let fg = text_on(ground);
    let tag = if ground == Colour::Yellow {
        PAPER
    } else {
        Colour::Yellow
    };
    d.canvas
        .fill(Rect::new(0, 0, d.w() as u32, d.h() as u32), ground);
    let m = 60;
    let author = clean(&s.by);
    let read_by = clean(&s.narrator).map(|n| format!("READ BY {}", caps(&n)));
    let series_line = match (clean(&s.series), number(&s.part)) {
        (Some(series), Some(n)) => format!("{} · No {n}", caps(&series)),
        (Some(series), None) => caps(&series),
        _ => "AUDIOBOOK".into(),
    };
    let svc = caps(&s.service);
    let part = number(&s.part);

    let (shelf_y, cover, spine) = if d.portrait {
        let shelf_y = 1240;
        let cover = Rect::new(m, shelf_y - 760, 760, 760);
        let spine = Rect::new(cover.right() + 30, 200, 170, (shelf_y - 200) as u32);
        (shelf_y, cover, spine)
    } else {
        let shelf_y = 960;
        let cover = Rect::new(250, shelf_y - 710, 710, 710);
        let spine = Rect::new(cover.right() + 30, 90, 160, (shelf_y - 90) as u32);
        (shelf_y, cover, spine)
    };

    if d.portrait {
        // Two plain spines at the right of the book.
        for (i, h) in [(0, 980), (1, 900)] {
            let r = Rect::new(spine.right() + 20 + i * 80, shelf_y - h, 64, h as u32);
            d.canvas.fill(r, INK);
            d.canvas.fill(Rect::new(r.x + 8, r.y + 40, 48, 4), ground);
        }
    } else {
        plain_spines(d, 40, shelf_y, 2, ground);
        plain_spines(d, spine.right() + 30, shelf_y, 4, ground);
    }

    // The spine of the book: the title, and the number at the foot.
    d.canvas.fill(spine, PAPER);
    d.canvas.outline(spine, 4, INK);
    let tag_h = if part.is_some() { spine.w as i32 } else { 0 };
    let title_len = spine.h as i32 - tag_h - 80;
    // A long title takes two lines on the spine, so that it is not cut.
    let spine_style = Style::new(Font::Display, 96.0).tracked(0.01);
    let spine_title = caps(&s.title);
    if shape(spine_style.with_px(64.0), &spine_title).width <= title_len as f32 {
        d.spine_text(
            spine_style,
            &spine_title,
            spine.x,
            spine.y + 40,
            title_len,
            spine.w as i32,
            INK,
        );
    } else {
        let (a, b) = halves(&spine_title);
        let half = (spine.w as i32 - 12) / 2;
        let st = spine_style.with_px(64.0);
        // The first line is at the right: the text reads from the top.
        d.spine_text(
            st,
            &a,
            spine.x + 6 + half,
            spine.y + 40,
            title_len,
            half,
            INK,
        );
        d.spine_text(st, &b, spine.x + 6, spine.y + 40, title_len, half, INK);
    }
    if let Some(n) = &part {
        let r = Rect::new(spine.x, spine.bottom() - tag_h, spine.w, tag_h as u32);
        d.canvas.fill(r, tag);
        d.canvas.outline(r, 4, INK);
        let (ns, nt) = fit_line(
            Style::new(Font::Display, 130.0),
            n,
            (spine.w - 24) as f32,
            48.0,
        );
        let base = r.y as f32 + (r.h as f32 + ns.cap_height()) / 2.0;
        d.line(ns, &nt, r.x, r.w as i32, base, Align::Centre, INK);
    }

    d.art_or_title(s.art.as_ref(), cover, INK, &cover_title(s));
    d.canvas.outline(cover, 4, INK);
    d.canvas.fill(Rect::new(0, shelf_y, d.w() as u32, 34), INK);

    let small = Style::new(Font::Bold, 34.0).tracked(0.12);
    let reader = Style::new(Font::Bold, 46.0).tracked(0.04);
    if d.portrait {
        // Above the shelf: the author and the reader.
        let w = spine.x - 30 - m;
        let mut base = 60.0 - 34.0;
        if let Some(a) = &author {
            let f = fit_box(
                Style::new(Font::Bold, 72.0),
                a,
                w as f32,
                160.0,
                2,
                1.05,
                40.0,
            );
            base = d.lines(&f, m, w, base + 34.0, 1.05, Align::Left, fg);
        }
        if let Some(r) = &read_by {
            let f = fit_box(reader, r, w as f32, 120.0, 2, 1.2, 28.0);
            d.lines(&f, m, w, base + 40.0, 1.2, Align::Left, fg);
        }
        // Under the shelf: the series and the service.
        let full = d.w() - 2 * m;
        let (ss, st) = fit_line(
            Style::new(Font::Display, 84.0).tracked(0.02),
            &series_line,
            full as f32,
            40.0,
        );
        let b1 = (shelf_y + 34 + 60) as f32 + ss.cap_height();
        d.line(ss, &st, m, full, b1, Align::Left, fg);
        let svc = if s.paused {
            format!("PAUSED · {svc}")
        } else {
            svc
        };
        let (vs, vt) = fit_line(small, &svc, full as f32, 28.0);
        d.line(vs, &vt, m, full, b1 + 80.0, Align::Left, fg);
    } else {
        let left_w = 700;
        let x = cover.x;
        let b1 = 1065.0;
        let b2 = 1135.0;
        if let Some(a) = &author {
            let (st, t) = fit_line(Style::new(Font::Bold, 64.0), a, left_w as f32, 34.0);
            d.line(st, &t, x, left_w, b1, Align::Left, fg);
        }
        if let Some(r) = &read_by {
            let (st, t) = fit_line(reader, r, left_w as f32, 28.0);
            d.line(st, &t, x, left_w, b2, Align::Left, fg);
        }
        let rx = x + left_w + 30;
        let rw = d.w() - m - rx;
        let top_line = if s.paused {
            format!("PAUSED · {series_line}")
        } else {
            series_line
        };
        let (st, t) = fit_line(small, &top_line, rw as f32, 28.0);
        d.line(st, &t, rx, rw, b1, Align::Right, fg);
        let (st, t) = fit_line(
            Style::new(Font::Bold, 28.0).tracked(0.2),
            &svc,
            rw as f32,
            28.0,
        );
        d.line(st, &t, rx, rw, b2, Align::Right, fg);
    }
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

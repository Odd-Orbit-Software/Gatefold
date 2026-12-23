//! Now-playing layouts for the small panels: 4" to 7.3", 600 × 400 to
//! 800 × 480.
//!
//! A small panel is not a 13.3" panel at a smaller scale. Its pixels have
//! almost the same real size, so it has room for much less. The rules:
//!
//! - Standard, in this module, shows each kind of item. Music has three
//!   more layouts (see [`crate::small_music`]).
//! - Standard has four items only: the cover, the title, the artist and
//!   the state.
//! - Each position is a part of the panel size. Each text size has a lower
//!   limit in millimetres, because a 4" panel has smaller pixels than a
//!   5.7" panel.
//! - The rules of [`crate::nowplaying`] apply: no account name, no grey,
//!   fixed slots, states as words, text as solid pixels.

use gatefold_panel::Colour;

use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage};

use crate::canvas::Rect;
use crate::nowplaying::{Align, Draw, Scene, cover_in};
use crate::text::{self, Fitted, Font, Style, caps, fit, fit_box, fit_line, shape};
use crate::{Dither, Fit, fit as fit_image};

/// The type sizes and the margin of a small panel, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sizes {
    pub margin: i32,
    pub title: f32,
    /// The smallest size of a long title, before "…".
    pub title_min: f32,
    pub artist: f32,
    pub artist_min: f32,
    /// The state line: capitals with letter space.
    pub small: f32,
}

impl Sizes {
    /// The space above the title, above the artist and above the state
    /// line, when the cover is above the text.
    fn gaps(&self) -> (f32, f32, f32) {
        (self.title * 0.62, self.artist * 0.56, self.small * 1.2)
    }

    /// `short` is the short side of the panel in pixels. `mm` gives the
    /// pixels of a real length.
    pub(crate) fn new(short: f32, mm: impl Fn(f32) -> f32) -> Self {
        let artist = (short * 0.052).max(mm(3.6)).round();
        Self {
            margin: (short * 0.054).round() as i32,
            title: (short * 0.070).max(mm(4.6)).round(),
            // A long title is never smaller than the artist under it.
            title_min: (short * 0.050).max(mm(3.9)).round().max(artist + 1.0),
            artist,
            artist_min: (short * 0.042).max(mm(3.2)).round(),
            small: (short * 0.040).max(mm(3.1)).round(),
        }
    }
}

/// The cover beside the text, for a wide panel (3:2 and wider). On a 4:3
/// panel, a cover of the full height leaves a text column of 150 px.
fn side_by_side(w: i32, h: i32, portrait: bool) -> bool {
    !portrait && w * 100 >= h * 145
}

/// The ground: the colour of the cover as a dark field. It becomes black
/// at three quarters of the height, so the text is on black, and the place
/// where the dots stop is a level band, not a shape from the cover.
///
/// The source is 3 pixels wide, so the ground keeps the colours of the
/// cover and no shape of it. The 13.3" layout uses 6 pixels: on a small
/// panel, that gives a shape of the size of the cover behind the text.
///
/// `linear` prepares the picture for the Pimoroni dither. That method
/// spreads the error in gamma-encoded values, so a dark tone gets too many
/// light dots and the ground becomes a mid grey. With `linear`, each value
/// changes from sRGB to linear light, and gets the share of light dots that
/// its real brightness needs. Two more steps keep the change to black
/// gradual:
///
/// - `linear` holds the colour of the black ink, and the values start
///   there. The dither gives no dots to a value that is darker than the
///   black ink, so without this step the dots stop at a hard line.
/// - Dark values are less than one step of 8 bits, so the function rounds
///   them with a fixed pattern of noise.
///
/// The Gatefold dither does not need `linear`, but on the 7-colour palette
/// it puts green dots in a dark neutral ground. The cause is not known.
/// One possible cause: the palette white is far from black, so green is
/// often the nearest ink to a dark grey.
///
/// `black_from` is the part of the height from which the ground is black.
/// The text starts there. The maximum is three quarters of the height.
fn ground(art: &RgbImage, w: u32, h: u32, black_from: f32, linear: Option<[u8; 3]>) -> RgbImage {
    let end = black_from.clamp(0.1, 0.75);
    let start = end / 3.0;
    let filled = fit_image(art, 64, (64 * h / w).max(1), Fit::COVER_CENTRE);
    let tiny = imageops::resize(&filled, 3, (3 * h / w).max(2), FilterType::Triangle);
    let wide = imageops::resize(&tiny, w, h, FilterType::Triangle);
    RgbImage::from_fn(w, h, |x, y| {
        let t = ((y as f32 / h as f32 - start) / (end - start)).clamp(0.0, 1.0);
        let k = 0.8 * (1.0 - t * t * (3.0 - 2.0 * t));
        let [r, g, b] = wide.get_pixel(x, y).0.map(|v| v as f32);
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        let dark = [r, g, b].map(|v| ((l + (v - l) * 0.7) * k).clamp(0.0, 255.0));
        Rgb(match linear {
            None => dark.map(|v| v as u8),
            Some(black) => {
                let noise = noise(x, y);
                std::array::from_fn(|c| {
                    let floor = black[c] as f32;
                    let v = floor + to_linear(dark[c] / 255.0) * (255.0 - floor);
                    (v + noise).floor().clamp(0.0, 255.0) as u8
                })
            }
        })
    })
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A fixed value from 0 to 1 for each pixel. The same picture always gets
/// the same noise, so the same scene always gives the same frame.
fn noise(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA6B);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    n = n.wrapping_mul(0x297A_2D39);
    n ^= n >> 15;
    (n >> 8) as f32 / (1u32 << 24) as f32
}

/// Make the lines of a centred title almost equal in width: "… and Back /
/// Again" becomes two lines of similar length. The size and the number of
/// lines do not change.
pub(crate) fn balance(f: Fitted, text: &str, max_width: f32) -> Fitted {
    let n = f.lines.len();
    let cut = |f: &Fitted| f.lines.last().is_some_and(|l| l.ends_with('…'));
    if n < 2 || cut(&f) {
        return f;
    }
    let style = f.style;
    let mut best = f;
    let (mut lo, mut hi) = (max_width / n as f32, max_width);
    for _ in 0..8 {
        let mid = (lo + hi) / 2.0;
        let g = fit(style, text, mid, n, style.px);
        if g.lines.len() == n && g.style.px == style.px && !cut(&g) {
            best = g;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    best
}

/// The letter space of the state line, as a part of the type size. The
/// line uses the first value with which it fits.
pub(crate) const TRACKS: [f32; 3] = [0.12, 0.06, TIGHT];
/// With this value, AUDIOBOOKSHELF fits in the narrowest column (4.0",
/// landscape).
pub(crate) const TIGHT: f32 = 0.02;

/// The number of lines that `state_line` draws: 2 when PAUSED goes on its
/// own line, and 1 in all other conditions.
pub(crate) fn state_rows(scene: &Scene, px: f32, tw: i32, two_lines: bool) -> usize {
    if !scene.paused || !two_lines {
        return 1;
    }
    let rest = format!(" · {}", caps(&scene.service));
    let one_line = TRACKS.iter().any(|&track| {
        let bold = Style::new(Font::Bold, px).tracked(track);
        let text_style = Style::new(Font::Text, px).tracked(track);
        text::width(bold, "PAUSED") + text::width(text_style, &rest) <= tw as f32
    });
    if one_line { 1 } else { 2 }
}

/// The state line: the service in capitals with letter space, in the text
/// weight. PAUSED is bold and comes first. `base` is the baseline of the
/// last line. If the line is too wide, the letter space gets smaller. If
/// it is still too wide and `two_lines` is true, PAUSED goes on its own
/// line above the service. Returns the baseline of the first line.
#[allow(clippy::too_many_arguments)]
pub(crate) fn state_line(
    d: &mut Draw,
    scene: &Scene,
    px: f32,
    x: i32,
    tw: i32,
    base: f32,
    align: Align,
    two_lines: bool,
    ink: Colour,
) -> f32 {
    let service = caps(&scene.service);
    let max = tw as f32;
    let start = |total: f32| match align {
        Align::Left => x as f32,
        Align::Centre => x as f32 + (max - total) / 2.0,
        Align::Right => (x + tw) as f32 - total,
    };
    let styles = |track: f32| {
        (
            Style::new(Font::Bold, px).tracked(track),
            Style::new(Font::Text, px).tracked(track),
        )
    };
    if !scene.paused {
        let (_, text_style) = TRACKS
            .map(styles)
            .into_iter()
            .find(|(_, t)| text::width(*t, &service) <= max)
            .unwrap_or(styles(TIGHT));
        let t = text::ellipsize(text_style, &service, max);
        d.line(text_style, &t, x, tw, base, align, ink);
        return base;
    }
    let rest = format!(" · {service}");
    for track in TRACKS {
        let (bold, text_style) = styles(track);
        let first = text::width(bold, "PAUSED");
        let total = first + text::width(text_style, &rest);
        if total <= max {
            let left = start(total);
            shape(bold, "PAUSED").draw(&mut d.canvas, left, base, ink);
            shape(text_style, &rest).draw(&mut d.canvas, left + first, base, ink);
            return base;
        }
    }
    let (bold, text_style) = styles(0.12);
    if two_lines {
        let (_, fits) = TRACKS
            .map(styles)
            .into_iter()
            .find(|(_, t)| text::width(*t, &service) <= max)
            .unwrap_or(styles(TIGHT));
        let t = text::ellipsize(fits, &service, max);
        d.line(fits, &t, x, tw, base, align, ink);
        let first = base - px * 1.5;
        d.line(bold, "PAUSED", x, tw, first, align, ink);
        return first;
    }
    // One line only: PAUSED stays, and the service loses its end.
    let (bold, text_style) = (bold.tracked(TIGHT), text_style.tracked(TIGHT));
    let first = text::width(bold, "PAUSED");
    let t = text::ellipsize(text_style, &rest, (max - first).max(0.0));
    let left = start(first + text::width(text_style, &t));
    shape(bold, "PAUSED").draw(&mut d.canvas, left, base, ink);
    shape(text_style, &t).draw(&mut d.canvas, left + first, base, ink);
    base
}

/// The cover in front of a dark blur of the cover, with the title, the
/// artist and the state in white.
pub(crate) fn standard(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let s = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = s.margin;
    let small = Style::new(Font::Text, s.small).tracked(0.12);
    let title_style = Style::new(Font::Bold, s.title);
    let artist_style = Style::new(Font::Text, s.artist);
    let (above_title, above_artist, above_state) = s.gaps();

    if side_by_side(w, h, d.portrait) {
        // The cover at the left. The text is a block at the bottom of the
        // column beside it. The last line of the block is on the bottom
        // edge of the cover.
        let side = (h - 2 * m).min(w * 52 / 100) as u32;
        let slot = Rect::new(m, (h - side as i32) / 2, side, side);
        let x = slot.right() + m * 6 / 5;
        let tw = w - x - m;
        // In a narrow column, PAUSED goes on its own line above the service.
        let rows = state_rows(scene, s.small, tw, true);
        let bottom = slot.bottom() as f32;
        let state_base = bottom - (rows - 1) as f32 * s.small * 1.5;
        let artist_base = state_base - small.cap_height() - s.small * 1.5;
        let artist = scene
            .now
            .artist
            .as_ref()
            .map(|a| fit(artist_style, a, tw as f32, 2, s.artist_min));
        let title_base = match &artist {
            Some(f) => block_top(f, artist_base, 1.2) - s.artist * 0.62,
            None => artist_base,
        };
        let title = fit_box(
            title_style,
            &scene.now.title,
            tw as f32,
            title_base - slot.y as f32,
            3,
            1.1,
            s.title_min,
        );
        // The ground is black where the text starts.
        let text_top = block_top(&title, title_base, 1.1);
        paint_ground(d, scene, (text_top - above_title) / h as f32);
        let cover = cover_in(scene, slot, true);
        d.cover(scene, cover, Colour::Black);
        state_line(
            d,
            scene,
            s.small,
            x,
            tw,
            bottom,
            Align::Left,
            true,
            Colour::White,
        );
        if let Some(f) = &artist {
            d.lines_up(f, x, tw, artist_base, 1.2, Align::Left, Colour::White);
        }
        d.lines_up(&title, x, tw, title_base, 1.1, Align::Left, Colour::White);
        return;
    }

    // The cover above the text, all on the centre line. The ground is black
    // from the bottom edge of the cover.
    let (side, two_lines_h) = stacked_cover(w, h, &s, d.portrait);
    let slot = Rect::new((w - side as i32) / 2, m, side, side);
    paint_ground(d, scene, slot.bottom() as f32 / h as f32);
    let cover = cover_in(scene, slot, true);
    d.cover(scene, cover, Colour::Black);
    let tw = w - 2 * m;
    // The title hangs under the cover. On a tall panel, the spare room is
    // above the state line, and a long title can have a third line.
    let top = slot.bottom() as f32 + above_title;
    let rows = state_rows(scene, s.small, tw, d.portrait);
    let state_top = (h - m) as f32 - (rows - 1) as f32 * s.small * 1.5 - small.cap_height();
    let artist_h = match scene.now.artist {
        Some(_) => above_artist + artist_style.cap_height(),
        None => 0.0,
    };
    let three_lines_h = title_style.cap_height() + 2.0 * s.title * 1.1;
    let room = state_top - above_state - artist_h - top;
    let (lines, title_h) = if d.portrait && room >= three_lines_h {
        (3, three_lines_h)
    } else {
        (2, two_lines_h)
    };
    let title = fit_box(
        title_style,
        &scene.now.title,
        tw as f32,
        title_h,
        lines,
        1.1,
        s.title_min,
    );
    let title = balance(title, &scene.now.title, tw as f32);
    let mut y = d.lines(&title, m, tw, top, 1.1, Align::Centre, Colour::White);
    if let Some(a) = &scene.now.artist {
        let (st, t) = fit_line(artist_style, a, tw as f32, s.artist_min);
        y += above_artist + st.cap_height();
        d.line(st, &t, m, tw, y, Align::Centre, Colour::White);
    }
    // A second state line has room only in portrait.
    let bottom = (h - m) as f32;
    state_line(
        d,
        scene,
        s.small,
        m,
        tw,
        bottom,
        Align::Centre,
        d.portrait,
        Colour::White,
    );
}

/// The side of the cover when it is above the text, and the height of the
/// title slot. The slot has room for two lines. In portrait, the two lines
/// have the full size. In landscape, the height is small: a title of one
/// line has the full size, and a title of two lines has the smallest size.
fn stacked_cover(w: i32, h: i32, s: &Sizes, portrait: bool) -> (u32, f32) {
    let m = s.margin;
    let title_style = Style::new(Font::Bold, s.title);
    let two = if portrait { s.title } else { s.title_min };
    let title_h = title_style
        .cap_height()
        .max(title_style.with_px(two).cap_height() + two * 1.1);
    let (above_title, above_artist, above_state) = s.gaps();
    let text_h = above_title
        + title_h
        + above_artist
        + Style::new(Font::Text, s.artist).cap_height()
        + above_state
        + Style::new(Font::Text, s.small).cap_height();
    let side = (w - 2 * m).min(h - 2 * m - text_h.ceil() as i32) as u32;
    (side, title_h)
}

/// The top of a block of lines that has its last baseline at `base`.
/// `Draw::lines_up` puts a block at the same position.
pub(crate) fn block_top(f: &Fitted, base: f32, leading: f32) -> f32 {
    let n = f.lines.len().max(1) as f32;
    base - f.style.px * leading * (n - 1.0) - f.style.cap_height()
}

/// Draw the ground. With no cover, the ground is black.
fn paint_ground(d: &mut Draw, scene: &Scene, black_from: f32) {
    let (w, h) = (d.w() as u32, d.h() as u32);
    let Some(art) = &scene.art else {
        d.canvas.fill(Rect::new(0, 0, w, h), Colour::Black);
        return;
    };
    // The Gatefold dither gives a smooth dark ground on Spectra 6, as on
    // the 13.3" panel. On 7 colours it gives a green ground.
    let seven = d.profile.palette.len() > 6;
    let black = d.profile.rgb(Colour::Black.code()).unwrap_or([0; 3]);
    let bg = ground(art, w, h, black_from, seven.then_some(black));
    let method = if seven {
        Dither::Pimoroni
    } else {
        Dither::FloydSteinberg
    };
    d.canvas.image(&bg, 0, 0, d.profile, method, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Orientation;
    use crate::nowplaying::{ArtTone, Layout, Media, Track, render};
    use gatefold_panel::PanelProfile;
    use image::{Rgb, RgbImage};

    fn scene(art: Option<RgbImage>, paused: bool) -> Scene {
        Scene {
            now: Track {
                title: "A Very Long Song Title That Does Not Fit on One Line of a Small Panel"
                    .into(),
                artist: Some("The Example Band and Their Many Friends".into()),
                album: None,
            },
            next: None,
            then: None,
            art,
            service: "Audiobookshelf".into(),
            paused,
            media: Media::Music,
        }
    }

    /// The five small panels.
    fn panels() -> Vec<PanelProfile> {
        let small: Vec<_> = PanelProfile::all()
            .into_iter()
            .filter(crate::is_small)
            .collect();
        assert_eq!(small.len(), 5);
        small
    }

    #[test]
    fn only_the_wide_panels_put_the_cover_beside_the_text() {
        assert!(!side_by_side(600, 448, false)); // 5.7", 4:3
        assert!(side_by_side(640, 400, false));
        assert!(side_by_side(600, 400, false));
        assert!(side_by_side(800, 480, false));
        assert!(!side_by_side(800, 480, true));
    }

    #[test]
    fn text_has_a_real_size_on_each_panel() {
        for p in panels() {
            let short = p.width.min(p.height) as f32;
            let s = Sizes::new(short, |mm| mm * p.ppi() / 25.4);
            let mm = |px: f32| px * 25.4 / p.ppi();
            // No text is smaller than 3 mm, also after a long title shrinks.
            assert!(mm(s.small) >= 3.0, "{}: state {} px", p.name, s.small);
            assert!(mm(s.artist_min) >= 3.0, "{}", p.name);
            assert!(mm(s.title_min) >= 3.8, "{}", p.name);
            assert!(s.title > s.artist && s.artist > s.small, "{}", p.name);
            assert!(s.title_min <= s.title && s.artist_min <= s.artist);
            // A long title is never smaller than the artist under it.
            assert!(s.title_min > s.artist, "{}", p.name);
        }
        // The 5.7" panel: the sizes of the approved renders.
        let p = PanelProfile::inky_impression_57();
        let s = Sizes::new(448.0, |mm| mm * p.ppi() / 25.4);
        assert_eq!(
            (s.margin, s.title, s.title_min, s.artist, s.small),
            (24, 31.0, 24.0, 23.0, 18.0)
        );
    }

    #[test]
    fn draws_each_small_panel_in_both_orientations() {
        let art = RgbImage::from_fn(300, 300, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                for art in [None, Some(art.clone())] {
                    for paused in [false, true] {
                        let f = render(
                            &scene(art.clone(), paused),
                            Layout::Standard,
                            &p,
                            o,
                            ArtTone::default(),
                        );
                        assert_eq!((f.width(), f.height()), (p.width, p.height), "{}", p.name);
                        assert_eq!(f.first_code_outside(&p.colours()), None, "{}", p.name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_text_is_on_black() {
        // A bright cover gives the ground much colour.
        let art = RgbImage::from_pixel(300, 300, Rgb([240, 40, 30]));
        for p in panels() {
            let inks =
                [p.rgb(Colour::Black.code()), p.rgb(Colour::White.code())].map(Option::unwrap);
            for o in [Orientation::Landscape, Orientation::Portrait] {
                let (w, h) = o.view_size(&p);
                let portrait = matches!(o, Orientation::Portrait);
                if side_by_side(w as i32, h as i32, portrait) {
                    continue;
                }
                let f = render(
                    &scene(Some(art.clone()), true),
                    Layout::Standard,
                    &p,
                    o,
                    ArtTone::default(),
                );
                let view = crate::preview(&f, &p, o);
                let s = Sizes::new(w.min(h) as f32, |mm| mm * p.ppi() / 25.4);
                let (side, _) = stacked_cover(w as i32, h as i32, &s, portrait);
                // All the rows below the cover have only black and white.
                for y in s.margin as u32 + side + 1..h {
                    for x in 0..w {
                        let px = view.get_pixel(x, y).0;
                        assert!(inks.contains(&px), "{} {o:?}: {px:?} at {x},{y}", p.name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_ground_with_no_art_is_black_with_white_text() {
        let p = PanelProfile::inky_impression_57();
        let f = render(
            &scene(None, false),
            Layout::Standard,
            &p,
            Orientation::Landscape,
            ArtTone::default(),
        );
        let white = f
            .pixels()
            .iter()
            .filter(|&&c| c == Colour::White.code())
            .count();
        let black = f
            .pixels()
            .iter()
            .filter(|&&c| c == Colour::Black.code())
            .count();
        assert_eq!(white + black, f.pixels().len());
        assert!(white > 5_000, "the record and the text: {white}");
        // The corners are ground.
        assert_eq!(f.get(2, 2), Colour::Black.code());
        assert_eq!(f.get(597, 445), Colour::Black.code());
    }

    #[test]
    fn a_long_title_gets_two_balanced_lines() {
        let style = Style::new(Font::Bold, 24.0);
        let text = "The Night We Drove All the Way to the Coast and Back Again";
        let f = fit(style, text, 552.0, 2, 24.0);
        assert_eq!(f.lines.len(), 2);
        let b = balance(f, text, 552.0);
        assert_eq!(b.lines.len(), 2);
        assert_eq!(b.style.px, 24.0);
        let (first, second) = (
            text::width(b.style, &b.lines[0]),
            text::width(b.style, &b.lines[1]),
        );
        assert!((first - second).abs() < first * 0.25, "{:?}", b.lines);
        assert_eq!(b.lines.join(" "), text);
        // One line stays one line.
        let one = balance(
            fit(style, "Harbour Lights", 552.0, 2, 24.0),
            "Harbour Lights",
            552.0,
        );
        assert_eq!(one.lines, ["Harbour Lights"]);
    }

    #[test]
    fn the_ground_is_black_where_the_text_is() {
        let art = RgbImage::from_pixel(64, 64, Rgb([230, 40, 30]));
        for linear in [None, Some([28, 24, 28])] {
            let g = ground(&art, 600, 448, 0.75, linear);
            let floor = linear.unwrap_or([0; 3]);
            // The top has the colour of the cover: more red than the black ink.
            assert!(g.get_pixel(300, 10).0[0] > floor[0] + 20);
            // From three quarters of the height, the ground is the black ink.
            for y in [336, 400, 447] {
                for x in [0, 300, 599] {
                    let p = g.get_pixel(x, y).0;
                    for c in 0..3 {
                        assert!(p[c] <= floor[c] + 1, "{linear:?} {x},{y}: {p:?}");
                    }
                }
            }
        }
        // The ground is black from the position that the layout gives.
        let g = ground(&art, 600, 448, 0.4, Some([28, 24, 28]));
        assert!(g.get_pixel(300, 5).0[0] > 48);
        assert!(g.get_pixel(300, 180).0[0] <= 29);
        // The noise has a fixed value for each pixel.
        assert_eq!(noise(17, 400), noise(17, 400));
        assert!((0.0..1.0).contains(&noise(599, 447)));
    }

    #[test]
    fn a_long_service_name_keeps_all_its_letters() {
        // The widest state line: a paused player and the longest service.
        for p in panels() {
            for o in [Orientation::Landscape, Orientation::Portrait] {
                let (w, h) = o.view_size(&p);
                let s = Sizes::new(w.min(h) as f32, |mm| mm * p.ppi() / 25.4);
                let portrait = matches!(o, Orientation::Portrait);
                let tw = if side_by_side(w as i32, h as i32, portrait) {
                    let side = (h as i32 - 2 * s.margin).min(w as i32 * 52 / 100);
                    w as i32 - (s.margin + side + s.margin * 6 / 5) - s.margin
                } else {
                    w as i32 - 2 * s.margin
                };
                // On one line, or on two lines where the layout has room.
                let text_style = Style::new(Font::Text, s.small).tracked(TIGHT);
                let bold = Style::new(Font::Bold, s.small).tracked(TIGHT);
                let service = text::width(text_style, "AUDIOBOOKSHELF");
                let one =
                    text::width(bold, "PAUSED") + text::width(text_style, " · AUDIOBOOKSHELF");
                let two_lines = side_by_side(w as i32, h as i32, portrait) || portrait;
                assert!(
                    one <= tw as f32 || (two_lines && service <= tw as f32),
                    "{} {o:?}: {one} or {service} in {tw}",
                    p.name
                );
            }
        }
    }
}

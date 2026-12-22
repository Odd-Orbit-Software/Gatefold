//! Text for the panel layouts.
//!
//! rustybuzz shapes the text (kerning, ligatures and the joining of Arabic and
//! Indic scripts from the GPOS and GSUB tables), and ab_glyph draws each
//! glyph. Each glyph pixel is solid: a pixel gets the colour when the glyph
//! covers half of it or more. Anti-aliased edges would turn into noise on this
//! panel (plan §5.6).
//!
//! Fonts, in the order that Gatefold tries them for each character:
//!
//! 1. Archivo (three static cuts): Latin, including Vietnamese.
//! 2. Noto Sans (three cuts): Greek and Cyrillic.
//! 3. Noto Sans Thai, Arabic, Hebrew and Devanagari (bold and text cuts).
//! 4. Noto Sans CJK Bold from the system (`fonts-noto-cjk`): Japanese,
//!    Korean and Chinese. Gatefold reads this font file only when a text
//!    needs it. It is 20 MB, too large to put into the program.
//!
//! The embedded fonts are made with `tools/fonts/make-panel-fonts.sh`. The SIL
//! Open Font License applies to all of them.
//!
//! Right-to-left text (Arabic, Hebrew) goes through the Unicode
//! bidirectional algorithm, one line at a time.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use ab_glyph::{Font as _, FontRef, GlyphId, PxScale, point};
use gatefold_panel::Colour;

use crate::canvas::Canvas;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    /// Archivo Extra Condensed Black: very large condensed capitals.
    Display,
    /// Archivo Semi Condensed Bold: titles.
    Bold,
    /// Archivo Medium: other text.
    Text,
}

macro_rules! font {
    ($f:literal) => {
        include_bytes!(concat!("../fonts/", $f))
    };
}

/// The embedded fonts: (bytes, size factor). The order is the face index.
const EMBEDDED: [(&[u8], f32); 14] = [
    (font!("archivo-display.ttf"), 1.0),
    (font!("archivo-bold.ttf"), 1.0),
    (font!("archivo-text.ttf"), 1.0),
    (font!("noto/noto-display.ttf"), 1.0),
    (font!("noto/noto-bold.ttf"), 1.0),
    (font!("noto/noto-text.ttf"), 1.0),
    (font!("noto/noto-thai-bold.ttf"), 1.0),
    (font!("noto/noto-thai-text.ttf"), 1.0),
    (font!("noto/noto-arabic-bold.ttf"), 1.0),
    (font!("noto/noto-arabic-text.ttf"), 1.0),
    (font!("noto/noto-hebrew-bold.ttf"), 1.0),
    (font!("noto/noto-hebrew-text.ttf"), 1.0),
    (font!("noto/noto-devanagari-bold.ttf"), 1.0),
    (font!("noto/noto-devanagari-text.ttf"), 1.0),
];

/// Where Linux distributions put Noto Sans CJK Bold. The faces in the file
/// are JP, KR, SC, TC and HK, in this order.
const CJK_PATHS: [&str; 4] = [
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc",
    "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Bold.ttc",
];

/// CJK ideographs are taller than Latin capitals at the same size. This
/// factor makes them look the same size as the Latin text next to them.
const CJK_SIZE: f32 = 0.9;

/// Face indices of the CJK faces, after the embedded faces.
const JP: usize = EMBEDDED.len();
const KR: usize = JP + 1;
const SC: usize = JP + 2;
const TC: usize = JP + 3;

struct Face {
    shaper: rustybuzz::Face<'static>,
    raster: FontRef<'static>,
    units: f32,
    /// ab_glyph scales to the font height, not to the em.
    height_per_em: f32,
    size: f32,
}

fn face_from(bytes: &'static [u8], index: u32, size: f32) -> Option<Face> {
    let shaper = rustybuzz::Face::from_slice(bytes, index)?;
    let raster = FontRef::try_from_slice_and_index(bytes, index).ok()?;
    let units = shaper.units_per_em() as f32;
    let height_per_em = raster.height_unscaled() / units;
    Some(Face {
        shaper,
        raster,
        units,
        height_per_em,
        size,
    })
}

/// A glyph image. `left` and `top` are from the pen position on the
/// baseline. `top` is negative above the baseline.
struct Bitmap {
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    cov: Vec<u8>,
}

struct Fonts {
    embedded: Vec<Face>,
    cjk: OnceLock<Vec<Face>>,
    glyphs: Mutex<HashMap<(usize, u16, u32), Arc<Bitmap>>>,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| Fonts {
        embedded: EMBEDDED
            .iter()
            .map(|&(b, s)| face_from(b, 0, s).expect("embedded font"))
            .collect(),
        cjk: OnceLock::new(),
        glyphs: Mutex::new(HashMap::new()),
    })
}

impl Fonts {
    fn cjk(&self) -> &[Face] {
        self.cjk.get_or_init(|| {
            for path in CJK_PATHS {
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                // Loaded once and kept for the life of the program.
                let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                let faces: Vec<Face> = (0..4)
                    .filter_map(|i| face_from(bytes, i, CJK_SIZE))
                    .collect();
                if faces.len() == 4 {
                    tracing::info!("CJK font: {path}");
                    return faces;
                }
            }
            tracing::warn!(
                "no CJK font: Japanese, Korean and Chinese text shows as boxes. \
                 Install the fonts-noto-cjk package"
            );
            Vec::new()
        })
    }

    fn face(&self, i: usize) -> &Face {
        if i < self.embedded.len() {
            &self.embedded[i]
        } else {
            &self.cjk()[i - self.embedded.len()]
        }
    }

    fn glyph(&self, face: usize, gid: u16, px: f32) -> Arc<Bitmap> {
        let key = (face, gid, (px * 4.0).round() as u32);
        if let Some(b) = self.glyphs.lock().expect("glyph cache").get(&key) {
            return b.clone();
        }
        let f = self.face(face);
        let scale = PxScale::from(px * f.size * f.height_per_em);
        let glyph = GlyphId(gid).with_scale_and_position(scale, point(0.0, 0.0));
        let bmp = match f.raster.outline_glyph(glyph) {
            Some(og) => {
                let b = og.px_bounds();
                let w = (b.max.x - b.min.x).max(0.0) as usize;
                let h = (b.max.y - b.min.y).max(0.0) as usize;
                let mut cov = vec![0u8; w * h];
                og.draw(|x, y, c| {
                    let (x, y) = (x as usize, y as usize);
                    if x < w && y < h {
                        cov[y * w + x] = (c.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                });
                Bitmap {
                    left: b.min.x as i32,
                    top: b.min.y as i32,
                    w,
                    h,
                    cov,
                }
            }
            None => Bitmap {
                left: 0,
                top: 0,
                w: 0,
                h: 0,
                cov: Vec::new(),
            },
        };
        let bmp = Arc::new(bmp);
        let mut cache = self.glyphs.lock().expect("glyph cache");
        if cache.len() > 4096 {
            cache.clear();
        }
        cache.insert(key, bmp.clone());
        bmp
    }

    fn has(&self, face: usize, c: char) -> bool {
        self.face(face).shaper.glyph_index(c).is_some()
    }
}

/// The embedded faces to try for a role, in order.
fn chain(role: Font) -> [usize; 6] {
    match role {
        Font::Display => [0, 3, 6, 8, 10, 12],
        Font::Bold => [1, 4, 6, 8, 10, 12],
        Font::Text => [2, 5, 7, 9, 11, 13],
    }
}

/// The CJK faces in the order for this text. Kana make Han characters
/// Japanese, Hangul makes them Korean. Other Han text is Chinese.
fn cjk_order(text: &str) -> [usize; 4] {
    let kana = text
        .chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9f}'));
    let hangul = text
        .chars()
        .any(|c| matches!(c, '\u{ac00}'..='\u{d7a3}' | '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}'));
    if kana {
        [JP, SC, TC, KR]
    } else if hangul {
        [KR, JP, SC, TC]
    } else {
        [SC, TC, JP, KR]
    }
}

/// Characters that take the font of the text around them: spaces,
/// punctuation that every font has, combining marks and joiners.
fn neutral(c: char) -> bool {
    c.is_whitespace()
        || c.is_ascii_punctuation()
        || matches!(c,
            '\u{0300}'..='\u{036f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
            | '\u{200b}'..='\u{200f}' | '\u{2010}'..='\u{2027}' | '\u{20d0}'..='\u{20ff}'
            | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}')
}

fn is_cjk(c: char) -> bool {
    matches!(c,
        '\u{1100}'..='\u{11ff}' | '\u{2e80}'..='\u{2fdf}' | '\u{3000}'..='\u{303f}'
        | '\u{3040}'..='\u{30ff}' | '\u{3100}'..='\u{31ff}' | '\u{3200}'..='\u{9fff}'
        | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}' | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3134f}')
}

/// Split `text` into parts that each use one face.
fn itemize(role: Font, text: &str) -> Vec<(Range<usize>, usize)> {
    let f = fonts();
    let embedded = chain(role);
    let mut cjk: Option<[usize; 4]> = None;
    let mut out: Vec<(Range<usize>, usize)> = Vec::new();
    let mut cur: Option<usize> = None;
    for (i, c) in text.char_indices() {
        let pick = if neutral(c) && cur.is_some_and(|k| f.has(k, c)) {
            cur.expect("checked")
        } else if let Some(&k) = embedded.iter().find(|&&k| f.has(k, c)) {
            k
        } else if is_cjk(c) && !f.cjk().is_empty() {
            let order = *cjk.get_or_insert_with(|| cjk_order(text));
            order.into_iter().find(|&k| f.has(k, c)).unwrap_or(order[0])
        } else {
            cur.unwrap_or(embedded[0])
        };
        match out.last_mut() {
            Some((r, k)) if *k == pick => r.end = i + c.len_utf8(),
            _ => out.push((i..i + c.len_utf8(), pick)),
        }
        cur = Some(pick);
    }
    out
}

/// A style: a font, a size in pixels and extra space between letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub font: Font,
    pub px: f32,
    /// Extra space after each letter, as a part of the size (0.05 = 5 %).
    pub tracking: f32,
}

impl Style {
    pub const fn new(font: Font, px: f32) -> Self {
        Self {
            font,
            px,
            tracking: 0.0,
        }
    }

    pub const fn tracked(mut self, tracking: f32) -> Self {
        self.tracking = tracking;
        self
    }

    pub fn with_px(mut self, px: f32) -> Self {
        self.px = px;
        self
    }

    fn primary(&self) -> usize {
        chain(self.font)[0]
    }

    fn sample(&self, c: char) -> Arc<Bitmap> {
        let f = fonts();
        let face = self.primary();
        let gid = f.face(face).shaper.glyph_index(c).map_or(0, |g| g.0);
        f.glyph(face, gid, self.px)
    }

    /// The height of a capital letter, in pixels.
    pub fn cap_height(&self) -> f32 {
        self.sample('H').h as f32
    }

    /// The height of a lowercase x, in pixels.
    pub fn x_height(&self) -> f32 {
        self.sample('x').h as f32
    }

    /// The depth of descenders below the baseline (for example in "g").
    pub fn descent(&self) -> f32 {
        let b = self.sample('g');
        (b.top + b.h as i32).max(0) as f32
    }
}

/// Shaped text: glyphs (face, glyph id, x, y) and the total width.
#[derive(Clone, Debug)]
pub struct Run {
    style: Style,
    glyphs: Vec<(usize, u16, f32, f32)>,
    pub width: f32,
}

/// Shape one part of one face, from `pen`. Returns the new pen position.
fn shape_part(
    style: Style,
    text: &str,
    face: usize,
    rtl: bool,
    pen: f32,
    out: &mut Vec<(usize, u16, f32, f32)>,
) -> f32 {
    let f = fonts().face(face);
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(text);
    buf.guess_segment_properties();
    buf.set_direction(if rtl {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    let shaped = rustybuzz::shape(&f.shaper, &[], buf);
    let scale = style.px * f.size / f.units;
    let track = style.px * style.tracking;
    let mut pen = pen;
    for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        out.push((
            face,
            info.glyph_id as u16,
            pen + pos.x_offset as f32 * scale,
            pos.y_offset as f32 * scale,
        ));
        pen += pos.x_advance as f32 * scale;
        // The display face has a narrow word space. At poster sizes the
        // words then run together, so add a tenth of the size.
        if style.font == Font::Display && text.as_bytes().get(info.cluster as usize) == Some(&b' ')
        {
            pen += style.px * 0.10;
        }
        // Letter spacing would break joined scripts, so only for Latin,
        // Greek and Cyrillic.
        if face < 6 {
            pen += track;
        }
    }
    pen
}

pub fn shape(style: Style, text: &str) -> Run {
    let mut glyphs = Vec::new();
    let mut pen = 0.0f32;
    let ascii = text.is_ascii();
    if ascii {
        pen = shape_part(style, text, style.primary(), false, pen, &mut glyphs);
    } else {
        let info = unicode_bidi::BidiInfo::new(text, None);
        for para in &info.paragraphs {
            let (levels, runs) = info.visual_runs(para, para.range.clone());
            for run in runs {
                let rtl = levels[run.start].is_rtl();
                let mut parts = itemize(style.font, &text[run.clone()]);
                if rtl {
                    parts.reverse();
                }
                for (r, face) in parts {
                    let part = &text[run.start + r.start..run.start + r.end];
                    pen = shape_part(style, part, face, rtl, pen, &mut glyphs);
                }
            }
        }
    }
    // No tracking after the last glyph, so the width is the ink width.
    if glyphs.last().is_some_and(|g| g.0 < 6) && !glyphs.is_empty() {
        pen -= style.px * style.tracking;
    }
    Run {
        style,
        glyphs,
        width: pen.max(0.0),
    }
}

pub fn width(style: Style, text: &str) -> f32 {
    shape(style, text).width
}

impl Run {
    /// Draw with the baseline at `baseline` and the pen start at `x`.
    pub fn draw(&self, canvas: &mut Canvas, x: f32, baseline: f32, c: Colour) {
        let f = fonts();
        for &(face, gid, gx, gy) in &self.glyphs {
            let b = f.glyph(face, gid, self.style.px);
            let left = (x + gx).round() as i32 + b.left;
            let top = (baseline - gy).round() as i32 + b.top;
            for row in 0..b.h {
                for col in 0..b.w {
                    if b.cov[row * b.w + col] >= 128 {
                        canvas.set(left + col as i32, top + row as i32, c);
                    }
                }
            }
        }
    }

    /// Draw along a circle. The baseline lies on the circle of `radius`
    /// around (`cx`, `cy`) and the middle of the text is at `angle` (radians,
    /// screen coordinates: 0 is right, π/2 is down). With `outward`, the tops
    /// of the letters point away from the centre and the text reads
    /// clockwise (use it above the centre). Otherwise they point to the
    /// centre and the text reads anticlockwise (use it below the centre).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_arc(
        &self,
        canvas: &mut Canvas,
        cx: f32,
        cy: f32,
        radius: f32,
        angle: f32,
        outward: bool,
        c: Colour,
    ) {
        let f = fonts();
        let dir = if outward { 1.0 } else { -1.0 };
        for &(face, gid, gx, gy) in &self.glyphs {
            let b = f.glyph(face, gid, self.style.px);
            if b.w == 0 || b.h == 0 {
                continue;
            }
            // The glyph centre along the baseline, from the text middle.
            let mid = gx + b.left as f32 + b.w as f32 / 2.0 - self.width / 2.0;
            let theta = angle + dir * mid / radius;
            let (s, co) = theta.sin_cos();
            // Up points away from the centre (outward) or to it.
            let up = (dir * co, dir * s);
            // Along points in the reading direction.
            let along = (-up.1, up.0);
            let base = (cx + radius * co, cy + radius * s);
            // Glyph-local box: u across, centred on 0; v up from the baseline.
            let half_w = b.w as f32 / 2.0;
            let v1 = -(b.top as f32) + gy;
            let v0 = v1 - b.h as f32;
            let corners = [(-half_w, v0), (half_w, v0), (-half_w, v1), (half_w, v1)];
            let pts: Vec<(f32, f32)> = corners
                .iter()
                .map(|&(u, v)| {
                    (
                        base.0 + u * along.0 + v * up.0,
                        base.1 + u * along.1 + v * up.1,
                    )
                })
                .collect();
            let minx = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32;
            let maxx = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
            let miny = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
            let maxy = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
            for py in miny..=maxy {
                for px in minx..=maxx {
                    let dx = px as f32 + 0.5 - base.0;
                    let dy = py as f32 + 0.5 - base.1;
                    let u = dx * along.0 + dy * along.1;
                    let v = dx * up.0 + dy * up.1;
                    let col = (u + half_w).floor();
                    let row = (v1 - v).floor();
                    if col < 0.0 || row < 0.0 {
                        continue;
                    }
                    let (col, row) = (col as usize, row as usize);
                    if col < b.w && row < b.h && b.cov[row * b.w + col] >= 128 {
                        canvas.set(px, py, c);
                    }
                }
            }
        }
    }
}

/// Text that fits in a box: its size and its lines.
#[derive(Clone, Debug)]
pub struct Fitted {
    pub style: Style,
    pub lines: Vec<String>,
}

impl Fitted {
    pub fn widest(&self) -> f32 {
        self.lines
            .iter()
            .map(|l| width(self.style, l))
            .fold(0.0, f32::max)
    }
}

/// True for characters that allow a line break before and after them:
/// Chinese and Japanese. Korean uses spaces between words.
fn breaks_between(c: char) -> bool {
    is_cjk(c)
        && !matches!(c, '\u{ac00}'..='\u{d7a3}' | '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}')
}

/// Characters that must not start a line.
fn closing(c: char) -> bool {
    matches!(
        c,
        '、' | '。'
            | '，'
            | '．'
            | '！'
            | '？'
            | '）'
            | '」'
            | '』'
            | '】'
            | '〕'
            | '〉'
            | '》'
            | 'ー'
            | '・'
            | '…'
            | '々'
            | 'ゝ'
            | 'ゞ'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'っ'
            | 'ゃ'
            | 'ゅ'
            | 'ょ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | ','
            | '.'
            | '!'
            | '?'
            | ')'
            | ']'
    )
}

/// Line-break pieces: (text, true when a space comes before it). Words
/// break at spaces. Chinese and Japanese also break between characters, but
/// closing punctuation stays with the character before it. A no-break
/// space (U+00A0) does not break: it becomes a space in its piece.
fn pieces(text: &str) -> Vec<(String, bool)> {
    const NBSP: char = '\u{a0}';
    let mut out = Vec::new();
    for word in text
        .split(|c: char| c.is_whitespace() && c != NBSP)
        .filter(|w| !w.is_empty())
    {
        let mut cur = String::new();
        let mut spaced = true;
        for c in word.chars() {
            let split = !cur.is_empty()
                && !closing(c)
                && (breaks_between(c) || cur.chars().last().is_some_and(breaks_between));
            if split {
                out.push((std::mem::take(&mut cur), spaced));
                spaced = false;
            }
            cur.push(if c == NBSP { ' ' } else { c });
        }
        if !cur.is_empty() {
            out.push((cur, spaced));
        }
    }
    out
}

/// Break `text` into lines of at most `max_width` at word boundaries (and
/// between CJK characters). Returns `None` if a piece is wider than
/// `max_width`.
fn wrap(style: Style, text: &str, max_width: f32) -> Option<Vec<String>> {
    let space = width(style, " ");
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0;
    for (piece, spaced) in pieces(text) {
        let w = width(style, &piece);
        if w > max_width {
            return None;
        }
        let gap = if spaced { space } else { 0.0 };
        if cur.is_empty() {
            cur = piece;
            cur_w = w;
        } else if cur_w + gap + w <= max_width {
            if spaced {
                cur.push(' ');
            }
            cur.push_str(&piece);
            cur_w += gap + w;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = piece;
            cur_w = w;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    Some(lines)
}

/// Cut `text` and add "…" so that it is at most `max_width` wide.
pub fn ellipsize(style: Style, text: &str, max_width: f32) -> String {
    if width(style, text) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_string()
            + "…";
        if width(style, &s) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_string()
        + "…"
}

/// The largest size from `max_px` down to `min_px` at which `text` fits in
/// `max_lines` lines of `max_width`. At `min_px`, the last line gets "…".
pub fn fit(style: Style, text: &str, max_width: f32, max_lines: usize, min_px: f32) -> Fitted {
    let text = text.trim();
    let mut px = style.px;
    loop {
        let s = style.with_px(px);
        if let Some(lines) = wrap(s, text, max_width)
            && lines.len() <= max_lines
        {
            return Fitted { style: s, lines };
        }
        if px <= min_px {
            break;
        }
        px = (px * 0.94).max(min_px);
    }
    let s = style.with_px(min_px);
    let mut lines = Vec::new();
    let mut rest = pieces(text);
    let join = |ps: &[(String, bool)]| {
        let mut out = String::new();
        for (p, sp) in ps {
            if *sp && !out.is_empty() {
                out.push(' ');
            }
            out.push_str(p);
        }
        out
    };
    while !rest.is_empty() && lines.len() < max_lines {
        let last = lines.len() + 1 == max_lines;
        // Take pieces while they fit.
        let mut n = 1;
        while n < rest.len() && width(s, &join(&rest[..n + 1])) <= max_width {
            n += 1;
        }
        let take = if last { rest.len() } else { n };
        let line = join(&rest[..take]);
        rest.drain(..take);
        lines.push(ellipsize(s, &line, max_width));
    }
    Fitted { style: s, lines }
}

/// The height of fitted lines: from the top of the capitals of the first
/// line to the baseline of the last line.
pub fn block_height(f: &Fitted, leading: f32) -> f32 {
    f.style.cap_height() + f.style.px * leading * (f.lines.len().max(1) as f32 - 1.0)
}

/// The largest size from `style.px` down to `min_px` at which `text` fits in
/// a box of `max_width` × `max_height`, in at most `max_lines` lines. The
/// height is from the top of the capitals to the last baseline. At `min_px`,
/// the lines that fit get "…".
pub fn fit_box(
    style: Style,
    text: &str,
    max_width: f32,
    max_height: f32,
    max_lines: usize,
    leading: f32,
    min_px: f32,
) -> Fitted {
    let text = text.trim();
    let mut px = style.px;
    loop {
        let s = style.with_px(px);
        if let Some(lines) = wrap(s, text, max_width)
            && lines.len() <= max_lines
        {
            let f = Fitted { style: s, lines };
            if block_height(&f, leading) <= max_height {
                return f;
            }
        }
        if px <= min_px {
            break;
        }
        px = (px * 0.95).max(min_px);
    }
    // At the smallest size: as many lines as the height allows.
    let s = style.with_px(min_px);
    let mut n = max_lines;
    while n > 1 && s.cap_height() + s.px * leading * (n as f32 - 1.0) > max_height {
        n -= 1;
    }
    fit(s, text, max_width, n, min_px)
}

/// One line: the largest size that fits on one line, down to `min_px`, then
/// "…".
pub fn fit_line(style: Style, text: &str, max_width: f32, min_px: f32) -> (Style, String) {
    let f = fit(style, text, max_width, 1, min_px);
    let line = f.lines.into_iter().next().unwrap_or_default();
    (f.style, line)
}

/// Capitals for display type. "ß" becomes "SS".
pub fn caps(text: &str) -> String {
    text.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kerning_comes_from_gpos() {
        let s = Style::new(Font::Display, 200.0);
        let av = width(s, "AV");
        let a = width(s, "A");
        let v = width(s, "V");
        assert!(av < a + v - 1.0, "AV {av} A+V {}", a + v);
    }

    #[test]
    fn fit_shrinks_then_wraps_then_cuts() {
        let s = Style::new(Font::Bold, 100.0);
        let f = fit(s, "Short", 1000.0, 2, 40.0);
        assert_eq!(f.style.px, 100.0);
        assert_eq!(f.lines, ["Short"]);
        let long = "A title that is much too long for one line of this box at all";
        let f = fit(s, long, 600.0, 2, 40.0);
        assert!(f.lines.len() <= 2);
        assert!(f.widest() <= 600.0, "{}", f.widest());
        let f = fit(s, &long.repeat(4), 600.0, 2, 40.0);
        assert_eq!(f.style.px, 40.0);
        assert!(f.lines[1].ends_with('…'));
        assert!(f.widest() <= 600.0);
    }

    #[test]
    fn cjk_breaks_between_characters() {
        let p: Vec<String> = pieces("東京の夜、雨 Night")
            .into_iter()
            .map(|p| p.0)
            .collect();
        assert_eq!(p, ["東", "京", "の", "夜、", "雨", "Night"]);
    }

    #[test]
    fn cyrillic_greek_and_rtl_text_have_glyphs() {
        for t in [
            "Кино — Группа крови",
            "Μάνος Χατζιδάκις",
            "فيروز",
            "שלום",
            "ภาษาไทย",
            "नमस्ते",
            "Sơn Tùng M-TP",
        ] {
            let run = shape(Style::new(Font::Bold, 60.0), t);
            assert!(run.width > 60.0, "{t}");
            assert!(
                run.glyphs.iter().all(|g| g.1 != 0),
                "{t} has a missing glyph"
            );
        }
    }

    #[test]
    fn text_is_solid_colour() {
        let mut c = Canvas::new(300, 120, Colour::White);
        shape(Style::new(Font::Bold, 80.0), "Gatefold").draw(&mut c, 10.0, 90.0, Colour::Black);
        let mut black = 0;
        for y in 0..120 {
            for x in 0..300 {
                let code = c.get(x, y).unwrap();
                assert!(code == Colour::Black.code() || code == Colour::White.code());
                black += (code == Colour::Black.code()) as u32;
            }
        }
        assert!(black > 1000, "{black}");
    }
}

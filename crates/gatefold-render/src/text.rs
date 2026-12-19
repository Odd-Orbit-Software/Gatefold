//! Text for the panel layouts.
//!
//! rustybuzz shapes the text (kerning and ligatures from the GPOS and GSUB
//! tables), and fontdue draws each glyph. Each glyph pixel is solid: a pixel
//! gets the colour when the glyph covers half of it or more. Anti-aliased
//! edges would turn into noise on this panel (plan §5.6).
//!
//! The fonts are three static cuts of Archivo (SIL Open Font License),
//! made with `tools/fonts/make-panel-fonts.sh`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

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

const DISPLAY: &[u8] = include_bytes!("../fonts/archivo-display.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/archivo-bold.ttf");
const TEXT: &[u8] = include_bytes!("../fonts/archivo-text.ttf");

struct Loaded {
    shaper: rustybuzz::Face<'static>,
    raster: fontdue::Font,
    units: f32,
}

type GlyphKey = (Font, u16, u32);
type Bitmap = (fontdue::Metrics, Vec<u8>);

struct Fonts {
    display: Loaded,
    bold: Loaded,
    text: Loaded,
    glyphs: Mutex<HashMap<GlyphKey, std::sync::Arc<Bitmap>>>,
}

fn load(bytes: &'static [u8]) -> Loaded {
    let shaper = rustybuzz::Face::from_slice(bytes, 0).expect("embedded font");
    let raster =
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).expect("embedded font");
    let units = shaper.units_per_em() as f32;
    Loaded {
        shaper,
        raster,
        units,
    }
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| Fonts {
        display: load(DISPLAY),
        bold: load(BOLD),
        text: load(TEXT),
        glyphs: Mutex::new(HashMap::new()),
    })
}

impl Fonts {
    fn get(&self, f: Font) -> &Loaded {
        match f {
            Font::Display => &self.display,
            Font::Bold => &self.bold,
            Font::Text => &self.text,
        }
    }

    fn glyph(&self, f: Font, gid: u16, px: f32) -> std::sync::Arc<Bitmap> {
        let key = (f, gid, (px * 4.0).round() as u32);
        let mut cache = self.glyphs.lock().expect("glyph cache");
        if cache.len() > 4096 {
            cache.clear();
        }
        cache
            .entry(key)
            .or_insert_with(|| std::sync::Arc::new(self.get(f).raster.rasterize_indexed(gid, px)))
            .clone()
    }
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

    /// The height of a capital letter, in pixels.
    pub fn cap_height(&self) -> f32 {
        let f = fonts();
        let loaded = f.get(self.font);
        let gid = loaded.raster.lookup_glyph_index('H');
        let (m, _) = &*f.glyph(self.font, gid, self.px);
        m.height as f32
    }

    /// The height of a lowercase x, in pixels.
    pub fn x_height(&self) -> f32 {
        let f = fonts();
        let loaded = f.get(self.font);
        let gid = loaded.raster.lookup_glyph_index('x');
        let (m, _) = &*f.glyph(self.font, gid, self.px);
        m.height as f32
    }

    /// The depth of descenders below the baseline (for example in "g").
    pub fn descent(&self) -> f32 {
        let f = fonts();
        let loaded = f.get(self.font);
        let gid = loaded.raster.lookup_glyph_index('g');
        let (m, _) = &*f.glyph(self.font, gid, self.px);
        (-m.ymin).max(0) as f32
    }
}

/// Shaped text: glyphs with their pen positions, and the total width.
#[derive(Clone, Debug)]
pub struct Run {
    style: Style,
    glyphs: Vec<(u16, f32, f32)>,
    pub width: f32,
}

pub fn shape(style: Style, text: &str) -> Run {
    let f = fonts();
    let loaded = f.get(style.font);
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(text);
    let out = rustybuzz::shape(&loaded.shaper, &[], buf);
    let scale = style.px / loaded.units;
    let track = style.px * style.tracking;
    let mut pen = 0.0f32;
    let mut glyphs = Vec::with_capacity(out.len());
    let infos = out.glyph_infos();
    for (i, (info, pos)) in infos.iter().zip(out.glyph_positions()).enumerate() {
        glyphs.push((
            info.glyph_id as u16,
            pen + pos.x_offset as f32 * scale,
            pos.y_offset as f32 * scale,
        ));
        pen += pos.x_advance as f32 * scale;
        // No tracking after the last glyph, so the width is the ink width.
        if i + 1 < infos.len() {
            pen += track;
        }
    }
    Run {
        style,
        glyphs,
        width: pen,
    }
}

pub fn width(style: Style, text: &str) -> f32 {
    shape(style, text).width
}

impl Run {
    /// Draw with the baseline at `baseline` and the pen start at `x`.
    pub fn draw(&self, canvas: &mut Canvas, x: f32, baseline: f32, c: Colour) {
        let f = fonts();
        for &(gid, gx, gy) in &self.glyphs {
            let bmp = f.glyph(self.style.font, gid, self.style.px);
            let (m, cov) = &*bmp;
            let left = (x + gx).round() as i32 + m.xmin;
            let top = (baseline - gy).round() as i32 - m.ymin - m.height as i32;
            for row in 0..m.height {
                for col in 0..m.width {
                    if cov[row * m.width + col] >= 128 {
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
        for &(gid, gx, gy) in &self.glyphs {
            let bmp = f.glyph(self.style.font, gid, self.style.px);
            let (m, cov) = &*bmp;
            if m.width == 0 || m.height == 0 {
                continue;
            }
            // The glyph centre along the baseline, from the text middle.
            let mid = gx + m.xmin as f32 + m.width as f32 / 2.0 - self.width / 2.0;
            let theta = angle + dir * mid / radius;
            let (s, co) = theta.sin_cos();
            // Up points away from the centre (outward) or to it.
            let up = (dir * co, dir * s);
            // Along points in the reading direction.
            let along = (-up.1, up.0);
            let base = (cx + radius * co, cy + radius * s);
            // Glyph-local box: u across, centred on 0; v up from the baseline.
            let half_w = m.width as f32 / 2.0;
            let v0 = m.ymin as f32 + gy;
            let v1 = v0 + m.height as f32;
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
                    if col < m.width && row < m.height && cov[row * m.width + col] >= 128 {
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

/// Break `text` into lines of at most `max_width` at word boundaries. A word
/// that is too long gets a line of its own. Returns `None` if a word is wider
/// than `max_width`.
fn wrap(style: Style, text: &str, max_width: f32) -> Option<Vec<String>> {
    let space = width(style, " ");
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0;
    for word in text.split_whitespace() {
        let w = width(style, word);
        if w > max_width {
            return None;
        }
        if cur.is_empty() {
            cur = word.to_string();
            cur_w = w;
        } else if cur_w + space + w <= max_width {
            cur.push(' ');
            cur.push_str(word);
            cur_w += space + w;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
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
    let mut rest: Vec<&str> = text.split_whitespace().collect();
    while !rest.is_empty() && lines.len() < max_lines {
        let last = lines.len() + 1 == max_lines;
        // Take words while they fit.
        let mut n = 0;
        let mut line = String::new();
        for (i, w) in rest.iter().enumerate() {
            let candidate = if line.is_empty() {
                w.to_string()
            } else {
                format!("{line} {w}")
            };
            if width(s, &candidate) > max_width && i > 0 {
                break;
            }
            line = candidate;
            n = i + 1;
        }
        rest.drain(..n);
        if last && !rest.is_empty() {
            line = format!("{line} {}", rest.join(" "));
            rest.clear();
        }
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

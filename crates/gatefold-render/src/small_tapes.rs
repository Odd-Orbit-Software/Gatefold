//! Cassette and case, Mixtape and Tape deck for the small panels.
//!
//! Each layout keeps the one idea of its 13.3" layout, in a new
//! arrangement for the size:
//!
//! - Cassette and case: the inlay card of a cassette case, with the cover
//!   and the artist on it, and the cassette below the title.
//! - Mixtape: a ruled card with the tracks as a numbered list, and an
//!   arrow at the track that plays.
//! - Tape deck: the five keys of a deck across the foot. The key of the
//!   state has a light.
//!
//! The drawings are flat and have no text. The sizes come from [`Sizes`].

use gatefold_panel::Colour;

use crate::canvas::Rect;
use crate::ink::text_on;
use crate::nowplaying::{Align, Draw, Scene, Track, cover_in, cover_ink};
use crate::shapes;
use crate::small::{Sizes, state_line, state_rows};
use crate::small_kit::{
    Column, Face, Labels, Words, best_plan, cassette, cassette_height, label_fills,
};
use crate::small_music::cut;
use crate::text::{self, Font, Style, block_height, fit, fit_line};

const INK: Colour = Colour::Black;
const PAPER: Colour = Colour::White;

fn clean(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn state(scene: &Scene) -> &'static str {
    if scene.paused {
        "PAUSED"
    } else {
        "NOW PLAYING"
    }
}

fn next_row(scene: &Scene) -> Option<String> {
    scene.next.as_ref().map(|n| format!("NEXT · {}", n.title))
}

fn fill_ground(d: &mut Draw, ground: Colour) {
    let (w, h) = (d.w() as u32, d.h() as u32);
    d.canvas.fill(Rect::new(0, 0, w, h), ground);
}

// ----------------------------------------------------------------- Tape deck

const KEYS: [&str; 5] = ["REWIND", "PLAY", "PAUSE", "FORWARD", "STOP"];
/// For a panel on which FORWARD is wider than its key.
const SHORT_KEYS: [&str; 5] = ["REW", "PLAY", "PAUSE", "FWD", "STOP"];

/// The symbol of key `i` in the centre of `key`.
fn key_symbol(d: &mut Draw, i: usize, key: Rect, c: Colour) {
    let cx = key.x as f32 + key.w as f32 / 2.0;
    let cy = key.y as f32 + key.h as f32 / 2.0;
    let u = key.h as f32 * 0.24;
    let mut tri = |x0: f32, dir: f32| {
        let p = [(x0, cy - u), (x0, cy + u), (x0 + dir * u * 1.3, cy)];
        shapes::triangle(&mut d.canvas, p, c);
    };
    match i {
        0 => {
            tri(cx, -1.0);
            tri(cx + u * 1.3, -1.0);
        }
        1 => tri(cx - u * 0.6, 1.0),
        3 => {
            tri(cx - u * 1.3, 1.0);
            tri(cx, 1.0);
        }
        2 => {
            let bar = (u * 0.62).round().max(2.0) as u32;
            let top = (cy - u).round() as i32;
            let tall = (2.0 * u).round() as u32;
            d.canvas
                .fill(Rect::new((cx - u * 0.9).round() as i32, top, bar, tall), c);
            d.canvas.fill(
                Rect::new((cx + u * 0.9).round() as i32 - bar as i32, top, bar, tall),
                c,
            );
        }
        _ => {
            let side = (1.7 * u).round() as u32;
            d.canvas.fill(
                Rect::new(
                    (cx - side as f32 / 2.0).round() as i32,
                    (cy - side as f32 / 2.0).round() as i32,
                    side,
                    side,
                ),
                c,
            );
        }
    }
}

/// The face of the deck: a black band at the foot with the five keys and
/// their words. The key of the state has a light: PLAY in green, or PAUSE
/// in yellow. Returns the band.
fn deck_keys(d: &mut Draw, scene: &Scene, z: &Sizes, ground: Colour) -> Rect {
    let (w, h, m) = (d.w(), d.h(), z.margin);
    let tw = w - 2 * m;
    let word = Style::new(Font::Display, (z.small * 1.05).round()).tracked(0.08);
    let cap = word.cap_height().ceil() as i32;
    let pad = (z.small * 0.8).round() as i32;
    let gap = (z.small * 0.5).round() as i32;
    let key_h = (z.small * 2.1).round() as i32;
    let band_h = pad + cap + gap + key_h + pad;
    let band = Rect::new(0, h - band_h, w as u32, band_h as u32);
    d.canvas.fill(band, INK);
    if ground == INK {
        d.canvas.fill(Rect::new(0, band.y, w as u32, 2), PAPER);
    }
    let between = (z.small * 0.6).round() as i32;
    let kw = (tw - 4 * between) / 5;
    let fits = |words: &[&str; 5]| words.iter().all(|t| text::width(word, t) <= kw as f32);
    let words = if fits(&KEYS) { KEYS } else { SHORT_KEYS };
    let on = if scene.paused { 2 } else { 1 };
    let lit = if scene.paused {
        Colour::Yellow
    } else {
        Colour::Green
    };
    for (i, text) in words.iter().enumerate() {
        let x = m + i as i32 * (kw + between);
        let active = i == on;
        let base = (band.y + pad + cap) as f32;
        let ink = if active { lit } else { PAPER };
        d.line(word, text, x, kw, base, Align::Centre, ink);
        let key = Rect::new(x, band.y + pad + cap + gap, kw as u32, key_h as u32);
        let rad = key_h as f32 * 0.14;
        if active {
            shapes::round_rect(&mut d.canvas, key, rad, lit);
        } else {
            shapes::round_ring(&mut d.canvas, key, rad, 2, PAPER);
        }
        key_symbol(d, i, key, if active { INK } else { PAPER });
        d.keep(key);
    }
    band
}

/// The height of the state line with `n` lines.
fn state_height(z: &Sizes, n: usize) -> f32 {
    Style::new(Font::Text, z.small).cap_height() + (n as f32 - 1.0) * z.small * 1.5
}

/// A tape deck. The cover, the title and the artist are on one ink of the
/// cover. The keys of the deck are across the foot.
pub(crate) fn tape_deck(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = cover_ink(scene, Colour::Blue);
    let fg = text_on(ground);
    fill_ground(d, ground);
    let band = deck_keys(d, scene, &z, ground);
    let tw = w - 2 * m;
    let (top, bottom) = (m, band.y - m);
    let area = (bottom - top) as f32;
    let gap = z.small * 1.1;
    let mut rows = Vec::new();
    // An album with the name of the artist does not show two times.
    let artist = clean(&scene.now.artist).unwrap_or("");
    if let Some(a) = clean(&scene.now.album).filter(|a| !a.eq_ignore_ascii_case(artist)) {
        rows.push(a.to_string());
    }
    rows.extend(next_row(scene));
    let words = Words {
        title: &scene.now.title,
        second: clean(&scene.now.artist),
        rows,
    };

    if d.portrait {
        let state_h = state_height(&z, state_rows(scene, z.small, tw, true));
        // The cover becomes smaller before NEXT goes away.
        let plans = [0.36, 0.43, 0.5].map(|share| {
            let room = area * share;
            (
                (),
                Column::fit(&z, Face::Caps, &words, tw as f32, room, z.title * 2.4, 3),
            )
        });
        let ((), col) = best_plan(plans.into());
        let text_h = col.height() + gap + state_h;
        let room = area - text_h - gap;
        let side = (room as i32).min(tw).max(0);
        let slot = Rect::new(
            (w - side) / 2,
            top + ((room - side as f32) / 2.0) as i32,
            side as u32,
            side as u32,
        );
        let cover = cover_in(scene, slot, true);
        d.cover(scene, cover, fg);
        d.keep(cover);
        col.draw(
            d,
            m,
            tw,
            bottom as f32 - text_h,
            Align::Centre,
            (fg, fg, fg),
        );
        state_line(
            d,
            scene,
            z.small,
            m,
            tw,
            bottom as f32,
            Align::Centre,
            true,
            fg,
        );
        return;
    }

    let side = (bottom - top).min((w as f32 * 0.46) as i32).max(0);
    let slot = Rect::new(m, top + (bottom - top - side) / 2, side as u32, side as u32);
    let cover = cover_in(scene, slot, false);
    d.cover(scene, cover, fg);
    d.keep(cover);
    let x = cover.right() + m;
    let cw = w - m - x;
    let state_h = state_height(&z, state_rows(scene, z.small, cw, true));
    let base = slot.bottom() as f32;
    state_line(d, scene, z.small, x, cw, base, Align::Left, true, fg);
    let room = base - state_h - gap - slot.y as f32;
    let col = Column::fit(&z, Face::Caps, &words, cw as f32, room, z.title * 2.6, 4);
    col.draw(d, x, cw, slot.y as f32, Align::Left, (fg, fg, fg));
}

// --------------------------------------------------------- Cassette and case

/// The artist and the album on the inlay card, in `w` × `room`. The album
/// goes away before the artist loses letters.
fn card_text(
    z: &Sizes,
    scene: &Scene,
    w: f32,
    room: f32,
) -> (Option<text::Fitted>, Option<(Style, String)>) {
    let Some(artist) = clean(&scene.now.artist) else {
        return (None, None);
    };
    let bold = Style::new(Font::Bold, z.artist);
    let one = fit(bold, artist, w, 1, z.artist_min);
    let two = if cut(&one) {
        let two = fit(bold.with_px(z.artist_min), artist, w, 2, z.artist_min);
        crate::small::balance(two, artist, w)
    } else {
        one.clone()
    };
    // An album with the name of the artist does not show two times.
    let other = |a: &&str| !a.eq_ignore_ascii_case(artist);
    // An album that is too long for the card does not show: a part of
    // a name has no use.
    let small = Style::new(Font::Text, z.small);
    let album = clean(&scene.now.album)
        .filter(other)
        .filter(|a| text::width(small, a) <= w)
        .map(|a| (small, a.to_string()));
    let height = |a: &text::Fitted, album: bool| {
        block_height(a, 1.15) + if album { z.small * 1.5 } else { 0.0 }
    };
    for (a, with_album) in [(&two, true), (&two, false), (&one, true), (&one, false)] {
        if height(a, with_album && album.is_some()) <= room {
            return (Some(a.clone()), album.filter(|_| with_album));
        }
    }
    (Some(one), None)
}

/// The height of the cassette in landscape, as a part of the height of
/// the column, from the largest (see [`best_plan`]).
const CASSETTE_SHARES: [f32; 3] = [0.44, 0.34, 0.25];

/// A cassette and its case. The inlay card of the case has the cover, the
/// artist and the album. The title is beside it, above the cassette.
pub(crate) fn cassette_case(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = cover_ink(scene, Colour::Red);
    let fg = text_on(ground);
    fill_ground(d, ground);
    let fills = label_fills(ground, scene.paused);
    let hub = if ground == Colour::Red {
        Colour::Blue
    } else {
        Colour::Red
    };
    let band = if ground == Colour::Yellow {
        Colour::Red
    } else {
        Colour::Yellow
    };
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.0).round() as i32;

    if d.portrait {
        let labels = Labels::fit(state(scene), scene.paused, &scene.service, z.small, tw);
        labels.draw(d, m, tw, top, false, fills);
        let after_labels = top + labels.height() + gap;
        let words = Words {
            title: &scene.now.title,
            second: clean(&scene.now.artist),
            rows: next_row(scene).into_iter().collect(),
        };
        // The text gets more room before NEXT goes away. The cassette
        // and the cover then become smaller.
        let plans = [0.26, 0.32, 0.38].map(|share| {
            let room = area as f32 * share;
            (
                (),
                Column::fit(&z, Face::Caps, &words, tw as f32, room, z.title * 2.2, 3),
            )
        });
        let ((), col) = best_plan(plans.into());
        // The cassette gives room to the cover on a short panel.
        let mut cas_w = 0;
        let mut side = 0;
        for share in [0.62, 0.5, 0.4, 0.32] {
            cas_w = (tw as f32 * share) as i32;
            let used = cassette_height(cas_w) + gap + col.height().ceil() as i32 + gap;
            side = (bottom - after_labels - used).min(tw).max(0);
            if side as f32 >= tw as f32 * 0.5 {
                break;
            }
        }
        let cas = Rect::new(
            (w - cas_w) / 2,
            bottom - cassette_height(cas_w),
            cas_w as u32,
            cassette_height(cas_w) as u32,
        );
        cassette(d, cas, PAPER, band, hub);
        let col_top = cas.y as f32 - gap as f32 - col.height();
        col.draw(d, m, tw, col_top, Align::Centre, (fg, fg, fg));
        let room = col_top as i32 - gap - after_labels;
        let slot = Rect::new(
            (w - side) / 2,
            after_labels + (room - side).max(0) / 2,
            side as u32,
            side as u32,
        );
        let cover = cover_in(scene, slot, true);
        d.canvas.fill(cover.grow(3), PAPER);
        d.cover(scene, cover, INK);
        d.keep(cover);
        return;
    }

    // The inlay card: the cover, and the artist and the album below it.
    let pad = (z.small * 0.7).round() as i32;
    let least = 2 * pad + (z.artist * 2.6) as i32;
    let side = (area - least).min((w as f32 * 0.42) as i32).max(0);
    let card = Rect::new(m, top, side as u32, area as u32);
    d.canvas.fill(card, PAPER);
    let slot = Rect::new(m, top, side as u32, side as u32);
    let cover = cover_in(scene, slot, true);
    d.cover(scene, cover, INK);
    d.keep(cover);
    d.canvas.outline(card, 2, INK);
    let room = (card.bottom() - slot.bottom() - 2 * pad) as f32;
    let cw2 = side - 2 * pad;
    let (artist, album) = card_text(&z, scene, cw2 as f32, room);
    if let Some(a) = &artist {
        let used = block_height(a, 1.15) + if album.is_some() { z.small * 1.5 } else { 0.0 };
        let y = slot.bottom() as f32 + pad as f32 + (room - used) / 2.0;
        let base = d.lines(a, card.x + pad, cw2, y, 1.15, Align::Left, INK);
        if let Some((s, t)) = &album {
            d.line(
                *s,
                t,
                card.x + pad,
                cw2,
                base + z.small * 1.5,
                Align::Left,
                INK,
            );
        }
    }

    // The column: the labels, the title and the cassette.
    let x = card.right() + m;
    let cw = w - m - x;
    let labels = Labels::fit(state(scene), scene.paused, &scene.service, z.small, cw);
    labels.draw(d, x, cw, top, false, fills);
    let after_labels = top + labels.height() + gap;
    let words = Words {
        title: &scene.now.title,
        second: None,
        rows: next_row(scene).into_iter().collect(),
    };
    // The title is the hero: the cassette becomes smaller before the
    // title loses letters.
    let plans = CASSETTE_SHARES.map(|share| {
        let cas_w = cw.min((area as f32 * share / 0.63) as i32);
        let cas = Rect::new(
            x,
            bottom - cassette_height(cas_w),
            cas_w as u32,
            cassette_height(cas_w) as u32,
        );
        let room = (cas.y - gap - after_labels) as f32;
        let col = Column::fit(&z, Face::Caps, &words, cw as f32, room, z.title * 2.6, 4);
        ((cas, room), col)
    });
    let ((cas, room), col) = best_plan(plans.into());
    cassette(d, cas, PAPER, band, hub);
    let y = after_labels as f32 + (room - col.height()).max(0.0) / 2.0;
    col.draw(d, x, cw, y, Align::Left, (fg, fg, fg));
}

// ------------------------------------------------------------------- Mixtape

/// The lines that the tracks need on the card. With `artists`, a track
/// with an artist has a second line.
fn track_lines(scene: &Scene, artists: bool) -> i32 {
    let line = |artist: &Option<String>| 1 + (artists && clean(artist).is_some()) as i32;
    line(&scene.now.artist)
        + scene.next.as_ref().map_or(0, |t| line(&t.artist))
        + scene.then.as_ref().map_or(0, |t| line(&t.artist))
}

/// The distance between two rules of the card.
fn rule_pitch(z: &Sizes) -> i32 {
    (z.artist * 1.7).round() as i32
}

fn card_head() -> impl Fn(&Sizes) -> Style {
    |z| Style::new(Font::Bold, (z.small * 1.15).round()).tracked(0.16)
}

/// The labels of a card of width `w`. They have one place for each
/// orientation, so they do not move from track to track. In portrait
/// they are beside MIXTAPE (true). In landscape they are at the foot of
/// the card (false). A long service name is at the foot in portrait too.
fn card_labels(scene: &Scene, z: &Sizes, w: i32, portrait: bool) -> (Labels, bool) {
    let pad = (z.small * 0.7).round() as i32;
    let inner = w - 2 * pad;
    let head_w = text::width(card_head()(z), "MIXTAPE").ceil() as i32 + pad;
    let fit = |room: i32| Labels::fit(state(scene), scene.paused, &scene.service, z.small, room);
    // One rule for the two: if they do not fit beside MIXTAPE in a row,
    // the two go to the foot. A usual state can go away there.
    let beside = fit(inner - head_w);
    if portrait && beside.in_row() {
        (beside, true)
    } else {
        (fit(inner), false)
    }
}

/// The ruled card of a mixtape in `card`: MIXTAPE, the tracks as a
/// numbered list with an arrow at the track that plays, and the two
/// labels. With `artists`, the artist of a track is on the line below
/// its title.
fn track_card(d: &mut Draw, scene: &Scene, z: &Sizes, card: Rect, artists: bool) {
    d.canvas.fill(card, PAPER);
    d.canvas.outline(card, 2, INK);
    let pad = (z.small * 0.7).round() as i32;
    let head = card_head()(z);
    let head_base = card.y as f32 + pad as f32 + head.cap_height();
    let inner = card.w as i32 - 2 * pad;
    d.line(
        head,
        "MIXTAPE",
        card.x + pad,
        inner,
        head_base,
        Align::Left,
        INK,
    );
    // The labels: beside MIXTAPE in portrait, at the foot in landscape.
    let fills = (
        if scene.paused {
            Colour::Red
        } else {
            Colour::Yellow
        },
        Colour::Green,
    );
    let head_w = text::width(head, "MIXTAPE").ceil() as i32 + pad;
    let (labels, beside) = card_labels(scene, z, card.w as i32, d.portrait);
    let mut first = card.y + pad + (head.cap_height() + z.small * 0.9) as i32;
    let mut foot = card.bottom() - pad;
    if beside {
        let y = card.y + pad / 2;
        labels.draw(d, card.x + pad + head_w, inner - head_w, y, true, fills);
        first = first.max(y + labels.height() + pad / 2);
    } else {
        foot -= labels.height();
        labels.draw(d, card.x + pad, inner, foot, true, fills);
        foot -= pad / 2;
    }
    // The rules have more distance if the list is short, so the list
    // uses the card. The text gets larger with the rules.
    let base_pitch = rule_pitch(z);
    let num_w = (z.artist * 2.4).round() as i32;
    let x = card.x + pad + num_w + pad;
    let tw = card.right() - pad - x;
    let tracks = [Some(&scene.now), scene.next.as_ref(), scene.then.as_ref()];
    // The artists show only if all the tracks then fit, and no artist
    // loses letters.
    let by_style = Style::new(Font::Text, z.small);
    let whole = tracks
        .iter()
        .flatten()
        .filter_map(|t| clean(&t.artist))
        .all(|a| text::width(by_style, a) <= tw as f32);
    let artists = artists && whole && track_lines(scene, true) <= (foot - first) / base_pitch;
    let need = track_lines(scene, artists);
    let pitch = ((foot - first) / (need + 1)).clamp(base_pitch, base_pitch * 3 / 2);
    let scale = pitch as f32 / base_pitch as f32;
    let rows = ((foot - first) / pitch).max(0);
    // The rules use all the height, so no part of the card is empty
    // paper with no rules.
    let pitch = if rows > 0 {
        (foot - first) / rows
    } else {
        pitch
    };
    for i in 1..=rows {
        let y = first + i * pitch;
        // A rule immediately above the edge of the card is a second
        // edge: it does not show.
        if card.bottom() - y < pitch / 2 {
            continue;
        }
        d.canvas
            .fill(Rect::new(card.x + 2, y, card.w - 4, 2), Colour::Blue);
    }
    if rows > 0 {
        d.canvas.fill(
            Rect::new(card.x + pad + num_w, first, 2, (rows * pitch) as u32),
            Colour::Red,
        );
    }
    // A title that is too long for one rule gets a second rule, if a
    // rule is free. Then all the titles get one size: the size of the
    // title that needs the smallest.
    let list: Vec<&Track> = tracks.iter().flatten().copied().collect();
    let face = |i: usize, px: f32| {
        if i == 0 {
            Style::new(Font::Bold, px)
        } else {
            Style::new(Font::Text, px)
        }
    };
    let full = z.artist * scale;
    let mut free = (rows - need).max(0);
    let mut two = vec![false; list.len()];
    let mut px = full;
    for (i, track) in list.iter().enumerate() {
        // A title gets a smaller size first, to the usual size of the
        // list. A second rule is for a title that is too long for that.
        let usual = text::width(face(i, z.artist), &track.title) <= tw as f32;
        if usual {
            px = px.min(
                fit_line(face(i, full), &track.title, tw as f32, z.artist)
                    .0
                    .px,
            );
        } else if free > 0 {
            free -= 1;
            two[i] = true;
            let f = fit(face(i, z.artist), &track.title, tw as f32, 2, z.small);
            px = px.min(f.style.px);
        } else {
            px = px.min(
                fit_line(face(i, full), &track.title, tw as f32, z.small)
                    .0
                    .px,
            );
        }
    }
    let number = Style::new(Font::Bold, px.max(z.artist));
    let mut row = 0;
    for (i, track) in list.iter().enumerate() {
        let by = clean(&track.artist).filter(|_| artists);
        let lines = 1 + two[i] as i32;
        if row + lines + by.is_some() as i32 > rows {
            break;
        }
        row += 1;
        let base = (first + row * pitch) as f32 - pitch as f32 * 0.24;
        if two[i] {
            let f = fit(face(i, px), &track.title, tw as f32, 2, px);
            for (k, t) in f.lines.iter().enumerate() {
                let b = base + (k as i32 * pitch) as f32;
                d.line(f.style, t, x, tw, b, Align::Left, INK);
            }
            row += f.lines.len() as i32 - 1;
        } else {
            let t = text::ellipsize(face(i, px), &track.title, tw as f32);
            d.line(face(i, px), &t, x, tw, base, Align::Left, INK);
        }
        let n = (i + 1).to_string();
        d.line(
            number,
            &n,
            card.x + pad,
            num_w - pad / 2,
            base,
            Align::Right,
            INK,
        );
        if i == 0 {
            // The arrow at the track that plays.
            let cy = base - number.cap_height() / 2.0;
            let u = number.cap_height() * 0.5;
            let ax = (card.x + pad) as f32;
            shapes::triangle(
                &mut d.canvas,
                [(ax, cy - u), (ax, cy + u), (ax + u * 1.3, cy)],
                Colour::Red,
            );
        }
        if let Some(by) = by {
            row += 1;
            let base = (first + row * pitch) as f32 - pitch as f32 * 0.24;
            let s = Style::new(Font::Text, z.small * scale.min(1.2));
            let (s, t) = fit_line(s, by, tw as f32, z.small);
            d.line(s, &t, x, tw, base, Align::Left, Colour::Blue);
        }
    }
}

/// A mixtape. The cover and the title are at the left. A ruled card has
/// the tracks as a numbered list.
pub(crate) fn mixtape(d: &mut Draw, scene: &Scene) {
    let (w, h) = (d.w(), d.h());
    let z = Sizes::new(w.min(h) as f32, |mm| d.mm(mm));
    let m = z.margin;
    let ground = cover_ink(scene, Colour::Yellow);
    let fg = text_on(ground);
    fill_ground(d, ground);
    let (top, bottom) = (m, h - m);
    let area = bottom - top;
    let tw = w - 2 * m;
    let gap = (z.small * 1.0).round() as i32;
    let by = clean(&scene.now.artist).map(|a| format!("by {a}"));
    let words = Words {
        title: &scene.now.title,
        second: by.as_deref(),
        rows: Vec::new(),
    };
    let empty = text_on(ground);

    if d.portrait {
        let pad = (z.small * 0.7).round() as i32;
        let pitch = rule_pitch(&z);
        // The labels are beside MIXTAPE, or they need room at the foot.
        let (labels, beside) = card_labels(scene, &z, tw, true);
        let head_h = (card_head()(&z).cap_height() + z.small * 0.9) as i32;
        let (head, foot) = if beside {
            (head_h.max(labels.height()), pad / 2)
        } else {
            (head_h, labels.height() + pad / 2 + pitch / 3)
        };
        let col = Column::fit(
            &z,
            Face::Caps,
            &words,
            tw as f32,
            area as f32 * 0.2,
            z.title * 2.0,
            3,
        );
        // The card shows fewer tracks if the cover then keeps 45 % of
        // the width.
        let mut card_h = 0;
        for tracks in (1..=track_lines(scene, false)).rev() {
            card_h = pad + head + tracks * pitch + foot + pad;
            let room = area - card_h - 2 * gap - col.height() as i32;
            if room as f32 >= tw as f32 * 0.45 {
                break;
            }
        }
        let card = Rect::new(m, bottom - card_h, tw as u32, card_h as u32);
        track_card(d, scene, &z, card, false);
        let col_top = card.y as f32 - gap as f32 - col.height();
        col.draw(d, m, tw, col_top, Align::Centre, (fg, fg, fg));
        let room = col_top as i32 - gap - top;
        let side = room.min(tw).max(0);
        let slot = Rect::new(
            (w - side) / 2,
            top + (room - side) / 2,
            side as u32,
            side as u32,
        );
        let cover = cover_in(scene, slot, true);
        d.cover(scene, cover, empty);
        d.keep(cover);
        return;
    }

    // The left column: the cover, and the title below it.
    let lw = (w as f32 * 0.44) as i32 - m;
    let col = Column::fit(
        &z,
        Face::Caps,
        &words,
        lw as f32,
        area as f32 * 0.5,
        z.title * 2.2,
        4,
    );
    let col_top = bottom as f32 - col.height();
    let room = col_top as i32 - gap - top;
    let side = room.min(lw).max(0);
    let slot = Rect::new(m, top, side as u32, side as u32);
    let cover = cover_in(scene, slot, false);
    d.cover(scene, cover, empty);
    d.keep(cover);
    col.draw(d, m, lw, col_top, Align::Left, (fg, fg, fg));
    let x = m + lw + m;
    let card = Rect::new(x, top, (w - m - x) as u32, area as u32);
    track_card(d, scene, &z, card, true);
}

//! The now-playing scene: its key for the Director, and its frame.

use anyhow::Result;
use gatefold_panel::{IndexedFrame, PanelProfile};
use gatefold_providers::{MediaItem, MediaKind};
use gatefold_render::nowplaying::{self, ArtTone, Scene, Track};

use crate::accounts::NowPlaying;
use crate::store::{Layout, Settings};

/// A key that changes when the screen must change: another account, another
/// item, pause or play, another layout or orientation. Up next is not part of
/// the key: a change to up next alone never causes a refresh (plan §5.3).
///
/// Only music has layouts now. For podcasts, films and TV, the key is `None`,
/// so the panel keeps the photos until their layouts come.
pub fn key(np: Option<&NowPlaying>, settings: &Settings) -> Option<String> {
    let np = np.filter(|n| matches!(n.item.kind, MediaKind::Track | MediaKind::Other))?;
    Some(format!(
        "{}\u{1f}{}\u{1f}{}\u{1f}{:?}\u{1f}{:?}\u{1f}{}",
        np.account,
        np.item.id,
        np.paused,
        settings.layout,
        settings.orientation,
        np.item.art.is_some(),
    ))
}

fn track(item: &MediaItem) -> Track {
    let clean = |s: &Option<String>| s.clone().filter(|v| !v.trim().is_empty());
    Track {
        title: item.title.clone(),
        artist: clean(&item.subtitle),
        album: clean(&item.context),
    }
}

pub fn layout(l: Layout) -> nowplaying::Layout {
    match l {
        Layout::TourBill => nowplaying::Layout::TourBill,
        Layout::CentreLabel => nowplaying::Layout::CentreLabel,
        Layout::RisoPrint => nowplaying::Layout::RisoPrint,
        Layout::Standard => nowplaying::Layout::Standard,
    }
}

/// Draw the scene. This is slow (about 1 s on a Pi Zero 2 W): call it from a
/// blocking task. Art that does not decode gives the layout with no art.
pub fn render(
    np: &NowPlaying,
    art: Option<&[u8]>,
    settings: &Settings,
    profile: &PanelProfile,
) -> Result<IndexedFrame> {
    let art = art.and_then(|bytes| {
        let limits = gatefold_render::DecodeLimits::for_target(profile.width, profile.width);
        match gatefold_render::decode(bytes, &limits) {
            Ok(img) => Some(img),
            Err(e) => {
                tracing::warn!("cannot read the cover art: {e}");
                None
            }
        }
    });
    let tone = match &art {
        Some(img) => {
            let method = settings
                .dither
                .resolve(gatefold_render::tone::colourfulness(img));
            ArtTone {
                method: method.render(),
                lift: method.shadow_lift(),
            }
        }
        None => ArtTone::default(),
    };
    let scene = Scene {
        now: track(&np.item),
        next: np.up_next.first().map(track),
        then: np.up_next.get(1).map(track),
        art,
        service: np.provider_name.to_string(),
        paused: np.paused,
    };
    Ok(nowplaying::render(
        &scene,
        layout(settings.layout),
        profile,
        settings.orientation.render(),
        tone,
    ))
}

//! The now-playing scene: its key for the Director, and its frame.

use std::time::Duration;

use anyhow::Result;
use gatefold_core::SceneInfo;
use gatefold_panel::{IndexedFrame, PanelProfile};
use gatefold_providers::{MediaItem, MediaKind};
use gatefold_render::nowplaying::{self, ArtTone, Scene, Track};
use gatefold_render::spoken::{self, Spoken};
use gatefold_render::video::{self, Video};

use crate::accounts::NowPlaying;
use crate::store::{AudiobookLayout, Layout, PodcastLayout, Settings, VideoLayout};

/// After the refresh time, this much more time for the art and the drawing
/// before an anticipated refresh.
const RENDER_MARGIN: Duration = Duration::from_secs(4);

/// Gatefold does not anticipate the track after a track that would stay on
/// the screen for less than this (plan §5.3, short tracks).
const SHORT: Duration = Duration::from_secs(15);

fn is_music(item: &MediaItem) -> bool {
    matches!(item.kind, MediaKind::Track | MediaKind::Other)
}

/// Every kind of item has a scene.
fn has_scene(item: &MediaItem) -> bool {
    is_music(item)
        || item.kind.is_video()
        || matches!(item.kind, MediaKind::Audiobook | MediaKind::PodcastEpisode)
}

/// The layout of the scene for this item, as a word for the key.
fn layout_of(item: &MediaItem, settings: &Settings) -> String {
    match item.kind {
        MediaKind::Audiobook => format!("{:?}", settings.now_playing.audiobook),
        MediaKind::PodcastEpisode => format!("{:?}", settings.now_playing.podcast),
        MediaKind::Movie | MediaKind::TvEpisode => {
            format!("{:?}", settings.now_playing.video_for(item.kind))
        }
        _ => format!("{:?}", settings.layout),
    }
}

/// True if the layout shows a wide picture and not the poster: the
/// television of Tube. A series view keeps the poster, because
/// a frame is from one episode.
pub fn wants_wide(np: &NowPlaying, settings: &Settings) -> bool {
    np.item.kind.is_video()
        && settings.now_playing.video_for(np.item.kind) == VideoLayout::Tube
        && current_view(np, settings) != View::Series
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// True if two tracks are from the same album: the same album name, and the
/// same album artist when the service gives it.
fn same_album(a: &MediaItem, b: &MediaItem) -> bool {
    is_music(a)
        && is_music(b)
        && clean(&a.context).is_some()
        && clean(&a.context) == clean(&b.context)
        && match (
            clean(&a.credits.album_artist),
            clean(&b.credits.album_artist),
        ) {
            (Some(x), Some(y)) => x == y,
            _ => true,
        }
}

/// What the scene shows for an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    /// The item: the track, the episode.
    Item,
    /// Album mode: the album, while it plays track after track.
    Album,
    /// Series mode: the series and the season of an episode.
    Series,
}

/// The view for an item. Album mode needs a track before or after this
/// track from the same album: the next track in the queue, or the track
/// before it. Thus a playlist in shuffle still shows each track.
fn view(
    item: &MediaItem,
    previous: Option<&MediaItem>,
    next: Option<&MediaItem>,
    settings: &Settings,
) -> View {
    let np = &settings.now_playing;
    if np.album_mode
        && (next.is_some_and(|n| same_album(item, n))
            || previous.is_some_and(|p| same_album(p, item)))
    {
        View::Album
    } else if np.series_mode && item.kind == MediaKind::TvEpisode && clean(&item.subtitle).is_some()
    {
        View::Series
    } else {
        View::Item
    }
}

/// The part of the key that names what shows: the item, the album or the
/// series and season.
fn shown_id(item: &MediaItem, view: View) -> String {
    match view {
        View::Item => item.id.clone(),
        View::Album => format!(
            "album\u{1e}{}\u{1e}{}",
            clean(&item.context).unwrap_or_default(),
            clean(&item.credits.album_artist).unwrap_or_default()
        ),
        View::Series => format!(
            "series\u{1e}{}\u{1e}{}",
            clean(&item.subtitle).unwrap_or_default(),
            clean(&item.credits.season).unwrap_or_default()
        ),
    }
}

fn item_key(
    account: &str,
    item: &MediaItem,
    view: View,
    paused: bool,
    settings: &Settings,
) -> String {
    format!(
        "{account}\u{1f}{}\u{1f}{paused}\u{1f}{}\u{1f}{:?}\u{1f}{}",
        shown_id(item, view),
        layout_of(item, settings),
        settings.orientation,
        item.art.is_some(),
    )
}

/// The scene for the Director. The key changes when the screen must change:
/// another account, another item, pause or play, another layout or
/// orientation. Up next is not part of the key: a change to up next alone
/// never causes a refresh (plan §5.3).
///
/// Music, audiobooks, podcasts, films and TV all have layouts.
///
/// With anticipation on, the result also has the key of the next track and
/// the time to start its refresh: the refresh time of the panel, plus a
/// margin for the drawing, before the current track ends.
pub fn info(
    np: Option<&NowPlaying>,
    settings: &Settings,
    profile: &PanelProfile,
) -> Option<SceneInfo> {
    let np = np.filter(|n| has_scene(&n.item))?;
    let key = current_key(np, settings);
    let next = (|| {
        // Only music changes often enough for anticipation.
        if !settings.now_playing.anticipate || np.paused || !is_music(&np.item) {
            return None;
        }
        let next = np.up_next.first().filter(|i| is_music(i))?;
        let polled = np.polled_at?;
        let duration = Duration::from_millis(np.item.duration_ms?);
        let left = duration.checked_sub(Duration::from_millis(np.progress_ms?))?;
        let lead =
            profile.expected_refresh(settings.refresh.now_playing.panel(), None) + RENDER_MARGIN;
        if duration < lead + SHORT {
            return None;
        }
        let start = (polled + left).checked_sub(lead)?;
        // In album mode, the next track of the same album has the same key:
        // the Director then has nothing to anticipate.
        Some((next_key(np, next, settings), start))
    })();
    Some(SceneInfo { key, next })
}

fn current_view(np: &NowPlaying, settings: &Settings) -> View {
    view(&np.item, np.previous.as_ref(), np.up_next.first(), settings)
}

fn current_key(np: &NowPlaying, settings: &Settings) -> String {
    item_key(
        &np.account,
        &np.item,
        current_view(np, settings),
        np.paused,
        settings,
    )
}

/// The key of the next item, when it plays: the current item is then its
/// previous item.
fn next_key(np: &NowPlaying, next: &MediaItem, settings: &Settings) -> String {
    let v = view(next, Some(&np.item), np.up_next.get(1), settings);
    item_key(&np.account, next, v, false, settings)
}

/// The now-playing state for a scene key: the current item, or the next item
/// for an anticipated refresh. `None` if the key is for neither.
pub fn for_key(np: &NowPlaying, key: &str, settings: &Settings) -> Option<NowPlaying> {
    if current_key(np, settings) == key {
        return Some(np.clone());
    }
    let next = np.up_next.first()?;
    (next_key(np, next, settings) == key).then(|| NowPlaying {
        item: next.clone(),
        paused: false,
        progress_ms: None,
        up_next: np.up_next[1..].to_vec(),
        polled_at: None,
        previous: Some(np.item.clone()),
        shelf: Vec::new(),
        ..np.clone()
    })
}

fn track(item: &MediaItem) -> Track {
    let clean = |s: &Option<String>| s.clone().filter(|v| !v.trim().is_empty());
    Track {
        title: item.title.clone(),
        artist: clean(&item.subtitle),
        album: clean(&item.context),
    }
}

/// Standard or Riso Print for a film, a TV episode, an audiobook or a
/// podcast, if the owner selected one of them. These are the music
/// layouts, with the words of the other kind.
fn flat_layout(
    kind: MediaKind,
    settings: &Settings,
    profile: &PanelProfile,
) -> Option<nowplaying::Layout> {
    use nowplaying::Layout::{RisoPrint, Standard};
    let np = &settings.now_playing;
    // A panel shows Standard for a layout that it does not have.
    match kind {
        MediaKind::Movie | MediaKind::TvEpisode => match np.video_for(kind).on(profile) {
            VideoLayout::Standard => Some(Standard),
            VideoLayout::RisoPrint => Some(RisoPrint),
            _ => None,
        },
        MediaKind::Audiobook => match np.audiobook.on(profile) {
            AudiobookLayout::Standard => Some(Standard),
            AudiobookLayout::RisoPrint => Some(RisoPrint),
            _ => None,
        },
        MediaKind::PodcastEpisode => match np.podcast.on(profile) {
            PodcastLayout::Standard => Some(Standard),
            PodcastLayout::RisoPrint => Some(RisoPrint),
            _ => None,
        },
        _ => None,
    }
}

/// "1 h 45 min", "45 min" or "2 h".
fn runtime_words(ms: u64) -> Option<String> {
    let m = (ms + 30_000) / 60_000;
    match (m / 60, m % 60) {
        (0, 0) => None,
        (0, m) => Some(format!("{m} min")),
        (h, 0) => Some(format!("{h} h")),
        (h, m) => Some(format!("{h} h {m} min")),
    }
}

/// The three lines of Standard and Riso Print for an item that is not
/// music: the headline, a second line and a small third line.
fn flat_track(i: &MediaItem, series: bool) -> Track {
    let c = &i.credits;
    let join = |parts: Vec<Option<String>>| {
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    };
    let runtime = i.duration_ms.and_then(runtime_words);
    match i.kind {
        MediaKind::Movie => Track {
            title: i.title.clone(),
            artist: join(vec![clean(&c.year), runtime]),
            album: clean(&c.rating),
        },
        MediaKind::TvEpisode => {
            let season = clean(&c.season).map(|s| format!("Series {s}"));
            let episode = clean(&c.episode).map(|e| format!("Episode {e}"));
            match clean(&i.subtitle) {
                // Series mode: nothing that changes at each episode.
                Some(show) if series => Track {
                    title: show,
                    artist: season,
                    album: clean(&c.rating),
                },
                Some(show) => Track {
                    title: show,
                    artist: Some(i.title.clone()),
                    album: join(vec![season, episode, clean(&c.year), runtime]),
                },
                None => Track {
                    title: i.title.clone(),
                    artist: join(vec![season, episode]),
                    album: join(vec![clean(&c.year), runtime]),
                },
            }
        }
        MediaKind::Audiobook => Track {
            title: i.title.clone(),
            artist: clean(&i.subtitle),
            album: join(vec![
                clean(&c.series).map(|s| match clean(&c.part) {
                    Some(p) => format!("{s}, book {p}"),
                    None => s,
                }),
                clean(&c.narrator).map(|n| format!("Read by {n}")),
            ]),
        },
        _ => Track {
            title: i.title.clone(),
            artist: clean(&i.subtitle),
            album: join(vec![
                clean(&c.episode).map(|e| format!("Episode {e}")),
                clean(&c.published),
            ]),
        },
    }
}

pub fn layout(l: Layout) -> nowplaying::Layout {
    l.render()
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
            let method = settings.dither.resolve(
                gatefold_render::tone::colourfulness(img),
                gatefold_render::dither::pimoroni_colour_loss(img, &profile.palette),
            );
            ArtTone {
                method: method.render(),
                lift: method.shadow_lift(),
            }
        }
        None => ArtTone::default(),
    };
    let orientation = settings.orientation.render();
    let kind = match np.item.kind {
        MediaKind::Audiobook => Some(spoken::Kind::Audiobook),
        MediaKind::PodcastEpisode => Some(spoken::Kind::Podcast),
        _ => None,
    };
    let shown = current_view(np, settings);
    if let Some(flat) = flat_layout(np.item.kind, settings, profile) {
        let scene = Scene {
            now: flat_track(&np.item, shown == View::Series),
            next: None,
            then: None,
            art,
            service: np.provider_name.to_string(),
            paused: np.paused,
            media: if np.item.kind.is_video() {
                nowplaying::Media::Video
            } else {
                nowplaying::Media::Spoken
            },
        };
        return Ok(nowplaying::render(&scene, flat, profile, orientation, tone));
    }
    if np.item.kind.is_video() {
        let i = &np.item;
        let c = &i.credits;
        let series = shown == View::Series;
        let v = Video {
            kind: if i.kind == MediaKind::Movie {
                video::Kind::Film
            } else {
                video::Kind::Episode
            },
            // Series mode: the series and its season, with nothing that
            // changes at each episode.
            title: if series {
                String::new()
            } else {
                i.title.clone()
            },
            show: i.subtitle.clone(),
            season: c.season.clone(),
            episode: c.episode.clone().filter(|_| !series),
            year: c.year.clone().filter(|_| !series),
            rating: c.rating.clone(),
            runtime_min: i
                .duration_ms
                .filter(|_| !series)
                .map(|ms| ((ms + 30_000) / 60_000) as u32),
            art,
            service: np.provider_name.to_string(),
            paused: np.paused,
        };
        let layout = match settings.now_playing.video_for(np.item.kind).on(profile) {
            VideoLayout::Tube => video::Layout::Tube,
            VideoLayout::OneSheet => video::Layout::OneSheet,
            VideoLayout::Rental => video::Layout::Rental,
            // flat_layout() draws these.
            VideoLayout::Standard | VideoLayout::RisoPrint => video::Layout::Tube,
        };
        return Ok(video::render(&v, layout, profile, orientation, tone));
    }
    if let Some(kind) = kind {
        let i = &np.item;
        let c = &i.credits;
        let s = Spoken {
            kind,
            title: i.title.clone(),
            by: i.subtitle.clone(),
            narrator: c.narrator.clone(),
            series: c.series.clone(),
            part: c.part.clone(),
            episode: c.episode.clone(),
            published: c.published.clone(),
            publisher: c.publisher.clone(),
            art,
            service: np.provider_name.to_string(),
            paused: np.paused,
            shelf: np
                .shelf
                .iter()
                .map(|b| spoken::Neighbour {
                    title: b.title.clone(),
                    author: b.author.clone(),
                })
                .collect(),
            due: Some(due_date(
                jiff::tz::TimeZone::system()
                    .to_datetime(jiff::Timestamp::now())
                    .date(),
            )),
        };
        let layout = match kind {
            spoken::Kind::Audiobook => match settings.now_playing.audiobook.on(profile) {
                AudiobookLayout::Listing => spoken::Layout::Listing,
                AudiobookLayout::Shelf => spoken::Layout::Shelf,
                AudiobookLayout::Library => spoken::Layout::Library,
                AudiobookLayout::Paperback => spoken::Layout::Paperback,
                AudiobookLayout::OpenBook => spoken::Layout::OpenBook,
                AudiobookLayout::Standard | AudiobookLayout::RisoPrint => spoken::Layout::Listing,
            },
            spoken::Kind::Podcast => match settings.now_playing.podcast.on(profile) {
                PodcastLayout::Ticket => spoken::Layout::Ticket,
                PodcastLayout::Listing => spoken::Layout::Listing,
                PodcastLayout::OnAir => spoken::Layout::OnAir,
                PodcastLayout::ArchiveTape => spoken::Layout::ArchiveTape,
                PodcastLayout::Standard | PodcastLayout::RisoPrint => spoken::Layout::Listing,
            },
        };
        return Ok(spoken::render(&s, layout, profile, orientation, tone));
    }
    let scene = if shown == View::Album {
        // Album mode: the album as the title, with no up next. Up next
        // changes at each track, and the screen does not.
        let i = &np.item;
        Scene {
            now: Track {
                title: clean(&i.context).unwrap_or_default(),
                artist: clean(&i.credits.album_artist).or_else(|| clean(&i.subtitle)),
                album: None,
            },
            next: None,
            then: None,
            art,
            service: np.provider_name.to_string(),
            paused: np.paused,
            media: nowplaying::Media::Music,
        }
    } else {
        Scene {
            now: track(&np.item),
            next: np.up_next.first().map(track),
            then: np.up_next.get(1).map(track),
            art,
            service: np.provider_name.to_string(),
            paused: np.paused,
            media: nowplaying::Media::Music,
        }
    };
    Ok(nowplaying::render(
        &scene,
        layout(settings.layout),
        profile,
        orientation,
        tone,
    ))
}

/// The date on the stamp of the library card: one week from `today`.
fn due_date(today: jiff::civil::Date) -> String {
    use jiff::ToSpan;
    let due = today.checked_add(7.days()).unwrap_or(today);
    due.strftime("%-d %b %Y").to_string().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gatefold_providers::ProviderKind;
    use std::time::Instant;

    fn item(id: &str, ms: u64) -> MediaItem {
        MediaItem {
            kind: MediaKind::Track,
            id: id.into(),
            title: id.into(),
            subtitle: None,
            context: None,
            duration_ms: Some(ms),
            credits: Default::default(),
            art: None,
            wide: None,
        }
    }

    #[test]
    fn anticipation_starts_the_refresh_time_before_the_end() {
        let profile = PanelProfile::inky_impression_13();
        let mut settings = Settings::default();
        let t = Instant::now();
        let np = NowPlaying {
            account: "a".into(),
            label: "label".into(),
            provider: ProviderKind::Subsonic,
            provider_name: "Navidrome",
            paused: false,
            item: item("one", 200_000),
            progress_ms: Some(50_000),
            up_next: vec![item("two", 180_000)],
            polled_at: Some(t),
            previous: None,
            shelf: Vec::new(),
        };
        let i = info(Some(&np), &settings, &profile).unwrap();
        let (next_key, start) = i.next.clone().unwrap();
        let lead =
            profile.expected_refresh(settings.refresh.now_playing.panel(), None) + RENDER_MARGIN;
        assert_eq!(start, t + Duration::from_secs(150) - lead);
        // The key of the anticipated item draws the next item.
        let n = for_key(&np, &next_key, &settings).unwrap();
        assert_eq!(n.item.id, "two");
        assert!(n.up_next.is_empty());
        // Paused, a short track, or the setting off: no anticipation.
        let paused = NowPlaying {
            paused: true,
            ..np.clone()
        };
        assert!(
            info(Some(&paused), &settings, &profile)
                .unwrap()
                .next
                .is_none()
        );
        let short = NowPlaying {
            item: item("one", 20_000),
            progress_ms: Some(1_000),
            ..np.clone()
        };
        assert!(
            info(Some(&short), &settings, &profile)
                .unwrap()
                .next
                .is_none()
        );
        settings.now_playing.anticipate = false;
        assert!(info(Some(&np), &settings, &profile).unwrap().next.is_none());
    }

    fn track_on(id: &str, album: &str, artist: &str, album_artist: Option<&str>) -> MediaItem {
        MediaItem {
            subtitle: Some(artist.into()),
            context: Some(album.into()),
            credits: gatefold_providers::Credits {
                album_artist: album_artist.map(str::to_string),
                ..Default::default()
            },
            ..item(id, 200_000)
        }
    }

    fn playing(item: MediaItem, next: Vec<MediaItem>, previous: Option<MediaItem>) -> NowPlaying {
        NowPlaying {
            account: "a".into(),
            label: "label".into(),
            provider: ProviderKind::Spotify,
            provider_name: "Spotify",
            paused: false,
            item,
            progress_ms: None,
            up_next: next,
            polled_at: None,
            previous,
            shelf: Vec::new(),
        }
    }

    fn key(np: &NowPlaying, settings: &Settings) -> String {
        info(Some(np), settings, &PanelProfile::inky_impression_13())
            .unwrap()
            .key
    }

    #[test]
    fn album_mode_keeps_the_key_for_the_tracks_of_an_album() {
        let mut s = Settings::default();
        s.now_playing.album_mode = true;
        let one = track_on("1", "LP", "Band", Some("Band"));
        let two = track_on("2", "LP", "Band", Some("Band"));
        let three = track_on("3", "LP", "Band", Some("Band"));
        let other = track_on("x", "Single", "Band", Some("Band"));
        // From the queue: the first track already shows the album.
        let first = playing(one.clone(), vec![two.clone()], None);
        let second = playing(two.clone(), vec![three.clone()], Some(one.clone()));
        assert_eq!(key(&first, &s), key(&second, &s));
        // The last track: no queue, but the track before is from the album.
        let last = playing(three.clone(), vec![other.clone()], Some(two.clone()));
        assert_eq!(key(&first, &s), key(&last, &s));
        // The track after the album shows the track.
        let after = playing(other.clone(), vec![], Some(three));
        assert_ne!(key(&last, &s), key(&after, &s));
        // Off: each track has its key.
        s.now_playing.album_mode = false;
        assert_ne!(key(&first, &s), key(&second, &s));
    }

    #[test]
    fn album_mode_shows_each_track_in_shuffle() {
        let mut s = Settings::default();
        s.now_playing.album_mode = true;
        let a = track_on("a", "LP one", "Band", None);
        let b = track_on("b", "LP two", "Band", None);
        let c = track_on("c", "LP three", "Band", None);
        let np = playing(b.clone(), vec![c.clone()], Some(a.clone()));
        let next = playing(c, vec![], Some(b));
        assert_ne!(key(&np, &s), key(&next, &s));
    }

    #[test]
    fn album_mode_with_no_queue_starts_at_the_second_track() {
        let mut s = Settings::default();
        s.now_playing.album_mode = true;
        let one = track_on("1", "LP", "Band", None);
        let two = track_on("2", "LP", "Band", None);
        let three = track_on("3", "LP", "Band", None);
        let first = playing(one.clone(), vec![], None);
        let second = playing(two.clone(), vec![], Some(one));
        let third = playing(three, vec![], Some(two));
        assert_ne!(key(&first, &s), key(&second, &s));
        assert_eq!(key(&second, &s), key(&third, &s));
    }

    #[test]
    fn a_compilation_is_one_album() {
        let mut s = Settings::default();
        s.now_playing.album_mode = true;
        let va = Some("Various Artists");
        let one = track_on("1", "Hits", "Singer A", va);
        let two = track_on("2", "Hits", "Singer B", va);
        let first = playing(one.clone(), vec![two.clone()], None);
        let second = playing(two, vec![], Some(one));
        assert_eq!(key(&first, &s), key(&second, &s));
        // Two albums with the same name by other artists are not one album.
        let x = track_on("x", "Greatest Hits", "A", Some("A"));
        let y = track_on("y", "Greatest Hits", "B", Some("B"));
        assert!(!same_album(&x, &y));
    }

    #[test]
    fn series_mode_keeps_the_key_for_the_episodes_of_a_season() {
        let mut s = Settings::default();
        s.now_playing.series_mode = true;
        let ep = |id: &str, season: &str, episode: &str| MediaItem {
            kind: MediaKind::TvEpisode,
            subtitle: Some("Show".into()),
            credits: gatefold_providers::Credits {
                season: Some(season.into()),
                episode: Some(episode.into()),
                ..Default::default()
            },
            ..item(id, 1_800_000)
        };
        let k = |i: MediaItem| key(&playing(i, vec![], None), &s);
        assert_eq!(k(ep("e1", "1", "1")), k(ep("e2", "1", "2")));
        assert_ne!(k(ep("e2", "1", "2")), k(ep("e9", "2", "1")));
        let mut off = s.clone();
        off.now_playing.series_mode = false;
        let k = |i: MediaItem| key(&playing(i, vec![], None), &off);
        assert_ne!(k(ep("e1", "1", "1")), k(ep("e2", "1", "2")));
    }

    #[test]
    fn the_due_date_is_one_week_later() {
        assert_eq!(due_date(jiff::civil::date(2026, 12, 20)), "27 DEC 2026");
        assert_eq!(due_date(jiff::civil::date(2026, 12, 28)), "4 JAN 2027");
    }

    #[test]
    fn a_pink_cover_shows_on_the_spectra_panel() {
        use crate::store::DitherMode;
        use gatefold_panel::Colour;
        // Pink art on a pink ground: the Pimoroni method makes it white.
        let cover = image::RgbImage::from_fn(300, 300, |x, y| {
            if (100..200).contains(&x) && (100..200).contains(&y) {
                image::Rgb([200, 80, 190])
            } else {
                image::Rgb([223, 142, 218])
            }
        });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(cover)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let profile = PanelProfile::inky_impression_13();
        let red = |dither: DitherMode| {
            let s = Settings {
                dither,
                ..Settings::default()
            };
            let np = playing(item("t", 200_000), vec![], None);
            let f = render(&np, Some(&png), &s, &profile).unwrap();
            let n = f.pixels().iter().filter(|&&c| c == Colour::Red.code());
            n.count() as f32 / f.pixels().len() as f32
        };
        assert!(red(DitherMode::Auto) > 0.05);
        assert!(red(DitherMode::Pimoroni) < 0.02);
    }

    #[test]
    fn standard_and_riso_print_show_each_kind() {
        use gatefold_providers::Credits;
        let film = MediaItem {
            kind: MediaKind::Movie,
            title: "The Long Harbour".into(),
            credits: Credits {
                year: Some("2023".into()),
                rating: Some("12A".into()),
                ..Default::default()
            },
            ..item("m", 6_300_000)
        };
        let t = flat_track(&film, false);
        assert_eq!(t.title, "The Long Harbour");
        assert_eq!(t.artist.as_deref(), Some("2023 · 1 h 45 min"));
        assert_eq!(t.album.as_deref(), Some("12A"));
        let episode = MediaItem {
            kind: MediaKind::TvEpisode,
            title: "The Long Night".into(),
            subtitle: Some("Marlow Fen".into()),
            credits: Credits {
                season: Some("2".into()),
                episode: Some("5".into()),
                ..Default::default()
            },
            ..item("e", 2_700_000)
        };
        let t = flat_track(&episode, false);
        assert_eq!(t.title, "Marlow Fen");
        assert_eq!(t.artist.as_deref(), Some("The Long Night"));
        assert_eq!(t.album.as_deref(), Some("Series 2 · Episode 5 · 45 min"));
        // Series mode shows nothing that changes at each episode.
        let t = flat_track(&episode, true);
        assert_eq!(
            (t.title.as_str(), t.artist.as_deref()),
            ("Marlow Fen", Some("Series 2"))
        );
        let book = MediaItem {
            kind: MediaKind::Audiobook,
            subtitle: Some("Ines Calloway".into()),
            credits: Credits {
                narrator: Some("Tom Varley".into()),
                ..Default::default()
            },
            ..item("b", 1)
        };
        assert_eq!(
            flat_track(&book, false).album.as_deref(),
            Some("Read by Tom Varley")
        );

        // The two layouts draw for each kind. No other layout is flat.
        let profile = PanelProfile::inky_impression_13();
        let mut s = Settings::default();
        assert_eq!(flat_layout(MediaKind::Movie, &s, &profile), None);
        assert_eq!(flat_layout(MediaKind::Track, &s, &profile), None);
        s.now_playing.video = VideoLayout::Standard;
        s.now_playing.tv = VideoLayout::RisoPrint;
        s.now_playing.audiobook = AudiobookLayout::RisoPrint;
        s.now_playing.podcast = PodcastLayout::Standard;
        assert_eq!(
            flat_layout(MediaKind::Movie, &s, &profile),
            Some(nowplaying::Layout::Standard)
        );
        assert_eq!(
            flat_layout(MediaKind::TvEpisode, &s, &profile),
            Some(nowplaying::Layout::RisoPrint)
        );
        // A small panel has the same layouts. Riso Print is flat there
        // too, and a layout of the kind is not.
        let small = PanelProfile::inky_impression_57();
        assert_eq!(
            flat_layout(MediaKind::TvEpisode, &s, &small),
            Some(nowplaying::Layout::RisoPrint)
        );
        let mut t = Settings::default();
        assert_eq!(flat_layout(MediaKind::Movie, &t, &small), None);
        assert_eq!(flat_layout(MediaKind::Audiobook, &t, &small), None);
        assert_eq!(flat_layout(MediaKind::PodcastEpisode, &t, &small), None);
        t.now_playing.video = VideoLayout::Rental;
        t.now_playing.audiobook = AudiobookLayout::Shelf;
        t.now_playing.podcast = PodcastLayout::OnAir;
        for kind in [
            MediaKind::Movie,
            MediaKind::Audiobook,
            MediaKind::PodcastEpisode,
        ] {
            assert_eq!(flat_layout(kind, &t, &small), None);
        }
        let pod = MediaItem {
            kind: MediaKind::PodcastEpisode,
            ..item("p", 1)
        };
        for i in [film.clone(), episode.clone(), book.clone(), pod.clone()] {
            assert!(flat_layout(i.kind, &s, &profile).is_some());
            let f = render(&playing(i, vec![], None), None, &s, &profile).unwrap();
            assert_eq!((f.width(), f.height()), (profile.width, profile.height));
        }

        // A small panel draws each kind with the default settings, in the
        // two orientations, with only the inks that it has.
        for profile in [
            PanelProfile::inky_impression_57(),
            PanelProfile::inky_impression_4(),
        ] {
            for orientation in [
                crate::store::Orientation::Landscape,
                crate::store::Orientation::Portrait,
            ] {
                let s = Settings {
                    orientation,
                    ..Settings::default()
                };
                for i in [
                    item("t", 1),
                    film.clone(),
                    episode.clone(),
                    book.clone(),
                    pod.clone(),
                ] {
                    let f = render(&playing(i, vec![], None), None, &s, &profile).unwrap();
                    assert_eq!((f.width(), f.height()), (profile.width, profile.height));
                    assert_eq!(f.first_code_outside(&profile.colours()), None);
                }
            }
        }
    }

    /// A small panel draws each layout of each kind. Two layouts of a
    /// kind do not give the same picture, so no layout is a second name
    /// for Standard.
    #[test]
    fn a_small_panel_draws_each_layout_of_each_kind() {
        let film = MediaItem {
            kind: MediaKind::Movie,
            title: "The Long Harbour".into(),
            ..item("f", 1)
        };
        let episode = MediaItem {
            kind: MediaKind::TvEpisode,
            subtitle: Some("Marlow Fen".into()),
            ..item("e", 1)
        };
        let book = MediaItem {
            kind: MediaKind::Audiobook,
            subtitle: Some("Imogen Hale".into()),
            ..item("b", 1)
        };
        let pod = MediaItem {
            kind: MediaKind::PodcastEpisode,
            subtitle: Some("Fen Radio".into()),
            ..item("p", 1)
        };
        for profile in PanelProfile::all()
            .into_iter()
            .filter(gatefold_render::is_small)
        {
            for orientation in [
                crate::store::Orientation::Landscape,
                crate::store::Orientation::Portrait,
            ] {
                let mut s = Settings {
                    orientation,
                    ..Settings::default()
                };
                let draw = |s: &Settings, i: &MediaItem| {
                    let f = render(&playing(i.clone(), vec![], None), None, s, &profile).unwrap();
                    assert_eq!((f.width(), f.height()), (profile.width, profile.height));
                    assert_eq!(f.first_code_outside(&profile.colours()), None);
                    f.pixels().to_vec()
                };
                let different = |frames: Vec<Vec<u8>>, what: &str| {
                    for (n, a) in frames.iter().enumerate() {
                        for b in &frames[n + 1..] {
                            assert!(a != b, "{} {what}: two layouts are equal", profile.name);
                        }
                    }
                };
                let mut frames = Vec::new();
                for l in Layout::ALL {
                    s.layout = l;
                    frames.push(draw(&s, &item("t", 1)));
                }
                different(frames, "music");
                for i in [&film, &episode] {
                    let mut frames = Vec::new();
                    for &l in VideoLayout::ALL {
                        s.now_playing.video = l;
                        s.now_playing.tv = l;
                        frames.push(draw(&s, i));
                    }
                    different(frames, "video");
                }
                let mut frames = Vec::new();
                for &l in AudiobookLayout::ALL {
                    s.now_playing.audiobook = l;
                    frames.push(draw(&s, &book));
                }
                different(frames, "audiobook");
                let mut frames = Vec::new();
                for &l in PodcastLayout::ALL {
                    s.now_playing.podcast = l;
                    frames.push(draw(&s, &pod));
                }
                different(frames, "podcast");
            }
        }
    }
}

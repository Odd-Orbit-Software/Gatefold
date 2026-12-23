//! Tests for the later small layouts. The scenes are the faults that the
//! owner and the reviews found in earlier layouts:
//!
//! - "Frost Is All Over": on the 13.3" panel, the tape hid NEXT in
//!   Cassette and case.
//! - "Cod Liver Oil & the Orange Juice": a pink cover, and an album with
//!   the name of the artist.
//! - A title that lost letters when a less important item kept its room.
//! - A service name that lost letters ("AUDIOBOOKSHE…").
//! - PAUSED that went away.
//! - An item with no series, no credits, no next track or no art.
//!
//! `Draw::line` keeps each line of text that it draws, and `Draw::keep`
//! keeps the box of each drawing. The tests use these two lists.

use gatefold_panel::{Colour, PanelProfile};
use image::{Rgb, RgbImage};

use crate::Orientation;
use crate::canvas::Rect;
use crate::nowplaying::{self, ArtTone, DRAWN, Drawn, KEPT, Media, Scene, Track};
use crate::small::Sizes;
use crate::spoken::{self, Neighbour, Spoken};
use crate::text::caps;
use crate::video::{self, Video};

const LONG: &str = "The Night We Drove All the Way to the Coast and Back Again";
const BOTH: [Orientation; 2] = [Orientation::Landscape, Orientation::Portrait];

fn panels() -> Vec<PanelProfile> {
    PanelProfile::all()
        .into_iter()
        .filter(crate::is_small)
        .collect()
}

fn sizes(p: &PanelProfile) -> Sizes {
    let short = p.width.min(p.height) as f32;
    Sizes::new(short, |mm| mm * p.ppi() / 25.4)
}

fn blue_art() -> RgbImage {
    RgbImage::from_fn(240, 240, |x, y| Rgb([30, (40 + (x + y) % 40) as u8, 200]))
}

/// A pink cover, as the cover that showed no art on the 13.3" panel.
fn pink_art() -> RgbImage {
    RgbImage::from_fn(240, 240, |x, y| {
        let d = (x as i32 - 120).pow(2) + (y as i32 - 130).pow(2);
        if d < 70 * 70 {
            Rgb([232, 120, 156])
        } else {
            Rgb([244, 166, 192])
        }
    })
}

fn poster() -> RgbImage {
    RgbImage::from_fn(200, 300, |_, y| {
        if y < 150 {
            Rgb([20, 30, 90])
        } else {
            Rgb([200, 40, 40])
        }
    })
}

fn still() -> RgbImage {
    RgbImage::from_fn(320, 180, |_, y| {
        if y < 100 {
            Rgb([60, 120, 200])
        } else {
            Rgb([40, 140, 60])
        }
    })
}

fn track(title: &str) -> Option<Track> {
    Some(Track {
        title: title.into(),
        artist: Some("The Quiet Weather".into()),
        album: None,
    })
}

struct Music {
    name: &'static str,
    scene: Scene,
    /// The title must keep all its letters on each panel.
    complete: bool,
}

fn music_scenes() -> Vec<Music> {
    let scene = |title: &str, artist: Option<&str>, album: Option<&str>| Scene {
        now: Track {
            title: title.into(),
            artist: artist.map(str::to_string),
            album: album.map(str::to_string),
        },
        next: track("Low Tide"),
        then: track("Sea Glass"),
        art: Some(blue_art()),
        service: "Spotify".into(),
        paused: false,
        media: Media::Music,
    };
    let usual = scene(
        "Harbour Lights",
        Some("The Quiet Weather"),
        Some("Songs for an Empty Pier"),
    );
    let mut frost = scene(
        "Frost Is All Over",
        Some("The Mary Wallopers, Radie Peat"),
        Some("Irish Rock N Roll"),
    );
    frost.next = track("Crowns Of England");
    frost.then = None;
    frost.paused = true;
    frost.art = Some(pink_art());
    let mut cod = scene(
        "Cod Liver Oil & the Orange Juice",
        Some("The Mary Wallopers"),
        Some("The Mary Wallopers"),
    );
    cod.art = Some(pink_art());
    let mut long = scene(
        LONG,
        Some("The Example Band and Their Many Friends"),
        Some("Songs for an Empty Pier, Volume Two"),
    );
    long.next = track("A Different Song With a Long Title Also");
    long.service = "YouTube Music".into();
    long.paused = true;
    let mut bare = scene("Harbour Lights", None, None);
    bare.next = None;
    bare.then = None;
    bare.service = "Audiobookshelf".into();
    bare.paused = true;
    vec![
        Music {
            name: "usual",
            scene: usual,
            complete: true,
        },
        Music {
            name: "frost",
            scene: frost,
            complete: true,
        },
        Music {
            name: "cod",
            scene: cod,
            complete: true,
        },
        Music {
            name: "long",
            scene: long,
            complete: false,
        },
        Music {
            name: "bare",
            scene: bare,
            complete: true,
        },
    ]
}

fn book(title: &str) -> Spoken {
    Spoken {
        kind: spoken::Kind::Audiobook,
        title: title.into(),
        by: Some("Imogen Hale".into()),
        narrator: Some("Tomás Reyes".into()),
        series: Some("Harbour Tales".into()),
        part: Some("2".into()),
        episode: None,
        published: None,
        publisher: None,
        art: Some(blue_art()),
        service: "Audiobookshelf".into(),
        paused: false,
        due: Some("27 DEC 2026".into()),
        shelf: ["Salt Road", "The Glass Orchard", "North of Nowhere"]
            .into_iter()
            .map(|t| Neighbour {
                title: t.into(),
                author: Some("Okoro".into()),
            })
            .collect(),
    }
}

fn podcast(title: &str) -> Spoken {
    Spoken {
        kind: spoken::Kind::Podcast,
        title: title.into(),
        by: Some("Fen Radio".into()),
        narrator: None,
        series: None,
        part: None,
        episode: Some("48".into()),
        published: Some("2026-12-18".into()),
        publisher: Some("Marsh House Audio".into()),
        art: Some(blue_art()),
        service: "Spotify".into(),
        paused: false,
        due: None,
        shelf: Vec::new(),
    }
}

fn episode(title: &str) -> Video {
    Video {
        kind: video::Kind::Episode,
        title: title.into(),
        show: Some("Marlow Fen".into()),
        season: Some("2".into()),
        episode: Some("5".into()),
        year: Some("2023".into()),
        rating: Some("12".into()),
        runtime_min: Some(52),
        art: Some(poster()),
        service: "Jellyfin".into(),
        paused: false,
    }
}

fn film(title: &str) -> Video {
    Video {
        kind: video::Kind::Film,
        title: title.into(),
        show: None,
        season: None,
        episode: None,
        year: Some("2024".into()),
        rating: Some("15".into()),
        runtime_min: Some(131),
        art: Some(poster()),
        service: "Plex".into(),
        paused: false,
    }
}

fn reset() {
    DRAWN.with(|l| l.borrow_mut().clear());
    KEPT.with(|l| l.borrow_mut().clear());
}

fn drawn() -> Vec<Drawn> {
    DRAWN.with(|l| l.borrow().clone())
}

fn kept() -> Vec<Rect> {
    KEPT.with(|l| l.borrow().clone())
}

/// The box of a line: from the top of the capitals to the baseline.
fn text_box(t: &Drawn) -> (f32, f32, f32, f32) {
    (t.left, t.top, t.left + t.width, t.base)
}

fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    // One pixel of contact is not an overlap.
    a.0 + 1.0 < b.2 && b.0 + 1.0 < a.2 && a.1 + 1.0 < b.3 && b.1 + 1.0 < a.3
}

/// The checks that apply to each scene with art.
///
/// - Each text has a real size.
/// - Each text is on the panel.
/// - No text is on another text.
/// - No text is on a drawing. `on_drawing` lists the texts that are on a
///   drawing by design: a sticker on the sleeve, a number on a disc.
fn check(what: &str, p: &PanelProfile, o: Orientation, on_drawing: &[String]) {
    let z = sizes(p);
    let (w, h) = o.view_size(p);
    let lines = drawn();
    assert!(!lines.is_empty(), "{what}: no text");
    for t in &lines {
        assert!(
            t.px >= z.small - 0.01,
            "{what}: '{}' has {} px, less than {}",
            t.text,
            t.px,
            z.small
        );
        let b = text_box(t);
        assert!(
            b.0 >= -1.0 && b.2 <= w as f32 + 1.0 && b.1 >= 0.0 && b.3 <= h as f32,
            "{what}: '{}' is not on the panel: {b:?}",
            t.text
        );
    }
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            assert!(
                !overlap(text_box(a), text_box(b)),
                "{what}: '{}' is on '{}'",
                a.text,
                b.text
            );
        }
    }
    for t in lines.iter().filter(|t| !on_drawing.contains(&t.text)) {
        for r in kept() {
            let k = (r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32);
            assert!(
                !overlap(text_box(t), k),
                "{what}: '{}' is on a drawing: {:?} and {k:?}",
                t.text,
                text_box(t)
            );
        }
    }
}

/// The largest lines that together are a part of `title`, joined.
fn hero(title: &str) -> (String, f32) {
    let all = caps(title);
    let lines: Vec<Drawn> = drawn()
        .into_iter()
        .filter(|t| all.contains(t.text.trim_end_matches('…').trim()) && !t.text.trim().is_empty())
        .collect();
    let px = lines.iter().map(|t| t.px).fold(0.0, f32::max);
    let text: Vec<String> = lines
        .iter()
        .filter(|t| t.px == px)
        .map(|t| t.text.clone())
        .collect();
    (text.join(" "), px)
}

fn has(text: &str) -> bool {
    drawn().iter().any(|t| t.text == text)
}

fn says(part: &str) -> bool {
    drawn().iter().any(|t| t.text.contains(part))
}

const TAPES: [nowplaying::Layout; 3] = [
    nowplaying::Layout::Cassette,
    nowplaying::Layout::Mixtape,
    nowplaying::Layout::TapeDeck,
];

#[test]
fn the_tape_layouts_pass_the_checks_with_the_earlier_faults() {
    for p in panels() {
        let z = sizes(&p);
        for o in BOTH {
            for layout in TAPES {
                for m in music_scenes() {
                    let what = format!("{} {o:?} {layout:?} {}", p.name, m.name);
                    reset();
                    let f = nowplaying::render(&m.scene, layout, &p, o, ArtTone::default());
                    assert_eq!(f.first_code_outside(&p.colours()), None, "{what}");
                    check(&what, &p, o, &[]);
                    let (text, px) = hero(&m.scene.now.title);
                    assert!(px >= z.title_min, "{what}: the title has {px} px");
                    if m.complete {
                        assert_eq!(text, caps(&m.scene.now.title), "{what}");
                    }
                    // PAUSED never goes away. The deck has it on a key.
                    if m.scene.paused {
                        assert!(says("PAUSE"), "{what}: no PAUSED");
                    }
                    // The service keeps its letters. The state line of
                    // the deck draws a paused service in a second way.
                    if !(layout == nowplaying::Layout::TapeDeck && m.scene.paused) {
                        assert!(has(&caps(&m.scene.service)), "{what}: the service");
                    }
                }
            }
        }
    }
}

#[test]
fn the_tape_layouts_draw_an_item_with_no_art() {
    for p in panels() {
        for o in BOTH {
            for layout in TAPES {
                for mut m in music_scenes() {
                    m.scene.art = None;
                    let f = nowplaying::render(&m.scene, layout, &p, o, ArtTone::default());
                    assert_eq!((f.width(), f.height()), (p.width, p.height));
                    assert_eq!(f.first_code_outside(&p.colours()), None, "{}", p.name);
                }
            }
        }
    }
}

/// The fault of the owner on the 13.3" panel: the tape hid NEXT.
#[test]
fn the_cassette_does_not_hide_the_next_track() {
    let frost = music_scenes().remove(1).scene;
    for p in panels() {
        reset();
        let o = Orientation::Landscape;
        nowplaying::render(
            &frost,
            nowplaying::Layout::Cassette,
            &p,
            o,
            ArtTone::default(),
        );
        let next = drawn().into_iter().find(|t| t.text.starts_with("NEXT"));
        let next = next.unwrap_or_else(|| panic!("{}: no NEXT", p.name));
        assert!(
            next.text.ends_with("Crowns Of England"),
            "{}: {}",
            p.name,
            next.text
        );
        // The cassette is the lowest drawing.
        let tape = kept().into_iter().max_by_key(|r| r.y).expect("a tape");
        assert!(
            next.base <= tape.y as f32,
            "{}: NEXT is on the tape",
            p.name
        );
    }
}

#[test]
fn an_album_with_the_name_of_the_artist_shows_one_time() {
    let cod = music_scenes().remove(2).scene;
    for p in panels() {
        for o in BOTH {
            for layout in TAPES {
                reset();
                nowplaying::render(&cod, layout, &p, o, ArtTone::default());
                let n = drawn()
                    .iter()
                    .filter(|t| t.text == "The Mary Wallopers")
                    .count();
                assert!(n <= 1, "{} {o:?} {layout:?}: {n} times", p.name);
            }
        }
    }
    // The inlay card of the 5.7" panel has room for the artist.
    let p = PanelProfile::inky_impression_57();
    reset();
    let o = Orientation::Landscape;
    nowplaying::render(
        &cod,
        nowplaying::Layout::Cassette,
        &p,
        o,
        ArtTone::default(),
    );
    assert!(has("The Mary Wallopers"));
}

#[test]
fn the_deck_has_a_light_on_the_key_of_the_state() {
    let p = PanelProfile::inky_impression_57();
    let mut scene = music_scenes().remove(0).scene;
    // A red cover: the ground has no green and no yellow.
    scene.art = Some(RgbImage::from_pixel(100, 100, Rgb([200, 30, 30])));
    let count = |scene: &Scene, c: Colour| {
        let f = nowplaying::render(
            scene,
            nowplaying::Layout::TapeDeck,
            &p,
            Orientation::Landscape,
            ArtTone::default(),
        );
        // The foot of the panel has the keys.
        let from = (p.height * 3 / 4) as usize * p.width as usize;
        f.pixels()[from..]
            .iter()
            .filter(|v| **v == c.code())
            .count()
    };
    assert!(count(&scene, Colour::Green) > 500);
    assert_eq!(count(&scene, Colour::Yellow), 0);
    scene.paused = true;
    assert!(count(&scene, Colour::Yellow) > 500);
    assert_eq!(count(&scene, Colour::Green), 0);
}

#[test]
fn the_mixtape_lists_the_tracks_in_their_sequence() {
    let p = PanelProfile::inky_impression_57();
    let scene = music_scenes().remove(0).scene;
    for o in BOTH {
        reset();
        nowplaying::render(
            &scene,
            nowplaying::Layout::Mixtape,
            &p,
            o,
            ArtTone::default(),
        );
        let base = |text: &str| {
            drawn()
                .iter()
                .find(|t| t.text == text)
                .unwrap_or_else(|| panic!("{o:?}: no '{text}'"))
                .base
        };
        assert!(has("MIXTAPE"));
        assert!(base("Harbour Lights") < base("Low Tide"));
        assert!(base("Low Tide") < base("Sea Glass"));
        for n in ["1", "2", "3"] {
            assert!(has(n), "{o:?}: no number {n}");
        }
    }
}

const BOOKS: [spoken::Layout; 4] = [
    spoken::Layout::Shelf,
    spoken::Layout::Library,
    spoken::Layout::Paperback,
    spoken::Layout::OpenBook,
];
const SHOWS: [spoken::Layout; 2] = [spoken::Layout::OnAir, spoken::Layout::ArchiveTape];

fn spoken_scenes(kind: spoken::Kind) -> Vec<(&'static str, Spoken, bool)> {
    let make = |t: &str| match kind {
        spoken::Kind::Audiobook => book(t),
        spoken::Kind::Podcast => podcast(t),
    };
    let short = match kind {
        spoken::Kind::Audiobook => "The Salt Road",
        spoken::Kind::Podcast => "The Eel Catchers",
    };
    let mut paused = make(short);
    paused.paused = true;
    let mut bare = make(short);
    bare.narrator = None;
    bare.series = None;
    bare.part = None;
    bare.episode = None;
    bare.publisher = None;
    bare.due = None;
    bare.shelf = Vec::new();
    let mut named = make(short);
    named.by = Some("The Unreasonably Long Name of a Weekly Show".into());
    named.series = Some("The Chronicles of the Outer Harbour Lights".into());
    named.paused = true;
    let long = make("The Cartographer of Unfinished Coastlines and Other Stories");
    vec![
        ("usual", make(short), true),
        ("paused", paused, true),
        ("bare", bare, true),
        ("long names", named, true),
        ("long title", long, false),
    ]
}

#[test]
fn the_book_and_show_layouts_pass_the_checks_with_the_earlier_faults() {
    for p in panels() {
        let z = sizes(&p);
        for o in BOTH {
            for (kind, layouts) in [
                (spoken::Kind::Audiobook, &BOOKS[..]),
                (spoken::Kind::Podcast, &SHOWS[..]),
            ] {
                for &layout in layouts {
                    for (name, s, complete) in spoken_scenes(kind) {
                        let what = format!("{} {o:?} {layout:?} {name}", p.name);
                        reset();
                        let f = spoken::render(&s, layout, &p, o, ArtTone::default());
                        assert_eq!(f.first_code_outside(&p.colours()), None, "{what}");
                        // The number of the book is on a disc, on the cover.
                        let disc = ["BOOK".to_string(), "2".to_string()];
                        check(&what, &p, o, &disc);
                        let (text, px) = hero(&s.title);
                        assert!(px >= z.title_min, "{what}: the title has {px} px");
                        if complete {
                            assert_eq!(text, caps(&s.title), "{what}");
                        }
                        if s.paused {
                            assert!(has("PAUSED"), "{what}: no PAUSED");
                        }
                        assert!(has(&caps(&s.service)), "{what}: the service");
                    }
                }
            }
        }
    }
}

#[test]
fn the_book_and_show_layouts_draw_an_item_with_no_art() {
    for p in panels() {
        for o in BOTH {
            for (kind, layouts) in [
                (spoken::Kind::Audiobook, &BOOKS[..]),
                (spoken::Kind::Podcast, &SHOWS[..]),
            ] {
                for &layout in layouts {
                    for (_, mut s, _) in spoken_scenes(kind) {
                        s.art = None;
                        let f = spoken::render(&s, layout, &p, o, ArtTone::default());
                        assert_eq!((f.width(), f.height()), (p.width, p.height));
                        assert_eq!(f.first_code_outside(&p.colours()), None, "{}", p.name);
                    }
                }
            }
        }
    }
}

/// The fault of Admit One: the name of the show was as large as the
/// title of the episode.
#[test]
fn the_show_is_not_larger_than_the_title_of_the_episode() {
    for p in panels() {
        for o in BOTH {
            for layout in SHOWS {
                reset();
                let s = podcast("The Eel Catchers");
                spoken::render(&s, layout, &p, o, ArtTone::default());
                let (_, title) = hero(&s.title);
                let show = drawn()
                    .into_iter()
                    .find(|t| t.text == "Fen Radio")
                    .unwrap_or_else(|| panic!("{} {o:?} {layout:?}: no show", p.name));
                assert!(show.px < title, "{} {o:?} {layout:?}", p.name);
            }
        }
    }
}

#[test]
fn the_sign_shows_the_state() {
    let p = PanelProfile::inky_impression_57();
    for o in BOTH {
        let mut s = podcast("The Eel Catchers");
        reset();
        spoken::render(&s, spoken::Layout::OnAir, &p, o, ArtTone::default());
        assert!(has("ON AIR") && !has("PAUSED"));
        s.paused = true;
        reset();
        spoken::render(&s, spoken::Layout::OnAir, &p, o, ArtTone::default());
        assert!(has("PAUSED") && !has("ON AIR"));
    }
}

#[test]
fn the_library_stamp_has_the_date() {
    for p in panels() {
        for o in BOTH {
            reset();
            let s = book("The Salt Road");
            spoken::render(&s, spoken::Layout::Library, &p, o, ArtTone::default());
            assert!(says("27 DEC 2026"), "{} {o:?}", p.name);
        }
    }
}

#[test]
fn the_number_of_the_book_keeps_its_place() {
    // A long series loses its end. The number of the book stays.
    let mut s = book("The Salt Road");
    s.series = Some("The Chronicles of the Outer Harbour Lights".into());
    for p in panels() {
        for o in BOTH {
            for layout in [spoken::Layout::OpenBook, spoken::Layout::Paperback] {
                reset();
                spoken::render(&s, layout, &p, o, ArtTone::default());
                assert!(
                    says("BOOK 2") || (has("BOOK") && has("2")),
                    "{} {o:?} {layout:?}",
                    p.name
                );
            }
        }
    }
}

const FILMS: [video::Layout; 2] = [video::Layout::OneSheet, video::Layout::Rental];

#[test]
fn the_film_layouts_pass_the_checks_with_the_earlier_faults() {
    let mut paused = episode("The Flood Gate");
    paused.paused = true;
    let mut wide = episode("The Flood Gate");
    wide.art = Some(still());
    let mut bare = film("The Long Harbour");
    bare.year = None;
    bare.rating = None;
    bare.runtime_min = None;
    let scenes = [
        ("episode", episode("The Flood Gate"), true),
        ("film", film("The Long Harbour"), true),
        ("paused", paused, true),
        ("wide still", wide, true),
        ("bare film", bare, true),
        (
            "long episode",
            episode("What the Water Remembered When the Flood Gate Opened"),
            true,
        ),
        (
            "long film",
            film("The Long Harbour and the Night of the Seven Lanterns"),
            false,
        ),
    ];
    for p in panels() {
        let z = sizes(&p);
        for o in BOTH {
            for layout in FILMS {
                for (name, v, complete) in &scenes {
                    let what = format!("{} {o:?} {layout:?} {name}", p.name);
                    reset();
                    let f = video::render(v, layout, &p, o, ArtTone::default());
                    assert_eq!(f.first_code_outside(&p.colours()), None, "{what}");
                    // The sticker of the shop is on the sleeve.
                    check(&what, &p, o, &[caps(&v.service)]);
                    let name = video::headline(v);
                    let (text, px) = hero(&name);
                    assert!(px >= z.title_min, "{what}: the name has {px} px");
                    if *complete {
                        assert_eq!(text, caps(&name), "{what}");
                    }
                    if v.paused {
                        assert!(has("PAUSED"), "{what}: no PAUSED");
                    }
                    assert!(has(&caps(&v.service)), "{what}: the service");
                    let mut none = v.clone();
                    none.art = None;
                    let f = video::render(&none, layout, &p, o, ArtTone::default());
                    assert_eq!(f.first_code_outside(&p.colours()), None, "{what}");
                }
            }
        }
    }
}

#[test]
fn the_plate_and_the_tape_show_the_state() {
    let p = PanelProfile::inky_impression_57();
    for o in BOTH {
        for (layout, playing) in [
            (video::Layout::OneSheet, "NOW SHOWING"),
            (video::Layout::Rental, "NOW WATCHING"),
        ] {
            let mut v = film("The Long Harbour");
            reset();
            video::render(&v, layout, &p, o, ArtTone::default());
            assert!(has(playing), "{o:?} {layout:?}");
            v.paused = true;
            reset();
            video::render(&v, layout, &p, o, ArtTone::default());
            assert!(has("PAUSED") && !has(playing), "{o:?} {layout:?}");
        }
    }
}

/// From the finish review: the reel kept its size and the typed rows
/// went away in portrait.
#[test]
fn the_archive_card_keeps_the_number_and_the_date() {
    let s = podcast("The Eel Catchers");
    for p in panels() {
        for o in BOTH {
            reset();
            spoken::render(&s, spoken::Layout::ArchiveTape, &p, o, ArtTone::default());
            assert!(has("PROGRAMME"), "{} {o:?}", p.name);
            // The two are two rows, or one row with the word EPISODE.
            let two = has("NUMBER") && has("DATE");
            let one = has("EPISODE") && says("48 · 18 Dec 2026");
            assert!(two || one, "{} {o:?}", p.name);
        }
    }
}

/// From the finish review: the author went away when the labels were
/// wide, and came back after a pause.
#[test]
fn the_shelf_shows_the_author_in_landscape() {
    for p in panels() {
        for paused in [false, true] {
            let mut s = book("The Salt Road");
            s.paused = paused;
            reset();
            let o = Orientation::Landscape;
            spoken::render(&s, spoken::Layout::Shelf, &p, o, ArtTone::default());
            assert!(says("by Imogen Hale"), "{} paused={paused}", p.name);
        }
    }
}

/// From the finish review: one list had three text sizes.
#[test]
fn the_tracks_of_a_mixtape_have_one_size() {
    for m in music_scenes() {
        for p in panels() {
            for o in BOTH {
                reset();
                nowplaying::render(
                    &m.scene,
                    nowplaying::Layout::Mixtape,
                    &p,
                    o,
                    ArtTone::default(),
                );
                let lines = drawn();
                let px = |text: &str| lines.iter().find(|t| t.text == text).map(|t| t.px);
                let sizes: Vec<f32> = ["Low Tide", "Sea Glass", "Crowns Of England"]
                    .into_iter()
                    .filter_map(px)
                    .collect();
                for s in &sizes {
                    assert_eq!(*s, sizes[0], "{} {o:?} {}", p.name, m.name);
                }
            }
        }
    }
}

/// From the finish review: a 16:9 still left half of the panel empty in
/// landscape. The picture is now at the top, and the name is below it.
#[test]
fn a_wide_still_has_the_name_below_it_in_landscape() {
    let mut v = episode("The Flood Gate");
    v.art = Some(still());
    for p in panels() {
        for layout in FILMS {
            reset();
            let o = Orientation::Landscape;
            video::render(&v, layout, &p, o, ArtTone::default());
            let name = drawn()
                .into_iter()
                .find(|t| t.text == "MARLOW FEN")
                .unwrap_or_else(|| panic!("{} {layout:?}: no name", p.name));
            let picture = kept().into_iter().next().expect("a picture");
            assert!(name.top >= picture.bottom() as f32, "{} {layout:?}", p.name);
            // The picture is wider than a third of the panel. Before, a
            // still was as narrow as a poster.
            assert!(picture.w * 3 > p.width, "{} {layout:?}", p.name);
        }
    }
}

/// From the finish review: on a short page, Open book kept the series and
/// the author went away. The cover now becomes smaller first.
#[test]
fn the_open_book_shows_the_author_and_the_number() {
    let s = book("The Salt Road");
    for p in panels() {
        for o in BOTH {
            reset();
            spoken::render(&s, spoken::Layout::OpenBook, &p, o, ArtTone::default());
            assert!(says("by Imogen Hale"), "{} {o:?}: the author", p.name);
            assert!(says("BOOK 2"), "{} {o:?}: the number", p.name);
        }
    }
}

/// From the second finish review: in portrait, the cassette and the
/// cover kept their size and NEXT went away.
#[test]
fn the_next_track_shows_in_portrait() {
    let scenes = music_scenes();
    for m in scenes.iter().take(2) {
        for p in panels() {
            for layout in [nowplaying::Layout::Cassette, nowplaying::Layout::TapeDeck] {
                reset();
                let o = Orientation::Portrait;
                nowplaying::render(&m.scene, layout, &p, o, ArtTone::default());
                let next = drawn().into_iter().find(|t| t.text.starts_with("NEXT"));
                let next = next.unwrap_or_else(|| panic!("{} {layout:?} {}", p.name, m.name));
                assert!(!next.text.ends_with('…'), "{} {layout:?}", p.name);
            }
        }
    }
}

/// From the second finish review: after a pause on a short card, the
/// number and the date went away while the labels kept their distance.
#[test]
fn the_archive_card_keeps_its_rows_after_a_pause() {
    let mut s = podcast("The Eel Catchers");
    s.paused = true;
    for p in panels() {
        for o in BOTH {
            reset();
            spoken::render(&s, spoken::Layout::ArchiveTape, &p, o, ArtTone::default());
            assert!(has("PAUSED"), "{} {o:?}", p.name);
            let two = has("NUMBER") && has("DATE");
            assert!(two || has("EPISODE"), "{} {o:?}", p.name);
        }
    }
}

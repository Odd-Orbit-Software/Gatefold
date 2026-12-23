//! Write a preview PNG of each spoken-word layout, in both orientations.
//!
//! cargo run --release -p gatefold-render --example spoken -- OUT_DIR [COVER] [--paused] [--bare] [--long] [--panel=ID]
//!
//! `--bare` leaves out the credits that a service can leave out. The data is
//! synthetic.

use gatefold_panel::PanelProfile;
use gatefold_render::nowplaying::ArtTone;
use gatefold_render::spoken::{Kind, Layout, Spoken, render};
use gatefold_render::{Orientation, decode, preview};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let out = std::path::Path::new(pos.first().expect("OUT_DIR"));
    std::fs::create_dir_all(out).expect("out dir");
    // `--panel=ID` selects a panel model. The default is the 13.3" panel.
    let profile = args
        .iter()
        .find_map(|a| a.strip_prefix("--panel="))
        .map_or_else(PanelProfile::inky_impression_13, |id| {
            PanelProfile::by_id(id).expect("a panel model")
        });
    let art = pos.get(1).map(|p| {
        let bytes = std::fs::read(p).expect("cover");
        decode(
            &bytes,
            &gatefold_render::DecodeLimits::for_target(1600, 1600),
        )
        .expect("decode")
    });
    let tag = pos
        .get(1)
        .and_then(|p| std::path::Path::new(p).file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "noart".into());
    let bare = has("--bare");
    let long = has("--long");
    let some = |v: &str| (!bare).then(|| v.to_string());
    let book = Spoken {
        kind: Kind::Audiobook,
        title: if long {
            "The Cartographer of Unfinished Coastlines and Other Stories".into()
        } else {
            "The Salt Road".into()
        },
        by: Some("Imogen Hale".into()),
        narrator: some("Tomás Reyes"),
        series: some("Harbour Tales"),
        part: some("2"),
        episode: None,
        published: None,
        publisher: None,
        art: art.clone(),
        service: "Audiobookshelf".into(),
        paused: has("--paused"),
        due: Some("27 DEC 2026".into()),
        shelf: if bare {
            Vec::new()
        } else {
            [
                ("Salt Road", "Okoro"),
                ("The Glass Orchard", "J. Vance"),
                ("North of Nowhere", "Lindqvist"),
                ("A Short Winter", "Abara"),
                ("The Clockmakers", "Tanaka"),
                ("Quiet Water", "Duarte"),
            ]
            .into_iter()
            .map(|(t, a)| gatefold_render::spoken::Neighbour {
                title: t.into(),
                author: Some(a.into()),
            })
            .collect()
        },
    };
    let episode = Spoken {
        kind: Kind::Podcast,
        title: if long {
            "What the Eel Catchers Knew About the Winter Floods".into()
        } else {
            "The Eel Catchers".into()
        },
        by: Some("Fen Radio".into()),
        narrator: None,
        series: None,
        part: None,
        episode: some("48"),
        published: Some("2026-12-18".into()),
        publisher: some("Marsh House Audio"),
        art,
        service: "Spotify".into(),
        paused: has("--paused"),
        due: Some("27 DEC 2026".into()),
        shelf: Vec::new(),
    };
    let sets = [
        (&book, Layout::Listing, "book-listing"),
        (&book, Layout::Shelf, "book-shelf"),
        (&book, Layout::Library, "book-library"),
        (&book, Layout::Paperback, "book-paperback"),
        (&book, Layout::OpenBook, "book-open-book"),
        (&episode, Layout::Ticket, "pod-ticket"),
        (&episode, Layout::Listing, "pod-listing"),
        (&episode, Layout::OnAir, "pod-on-air"),
        (&episode, Layout::ArchiveTape, "pod-archive-tape"),
    ];
    for (s, layout, slug) in sets {
        for (o, name) in [(Orientation::Landscape, "l"), (Orientation::Portrait, "p")] {
            let t = std::time::Instant::now();
            let frame = render(s, layout, &profile, o, ArtTone::default());
            let ms = t.elapsed().as_millis();
            let img = preview(&frame, &profile, o);
            let path = out.join(format!("{tag}-{slug}-{name}.png"));
            img.save(&path).expect("save");
            println!("{} {ms} ms", path.display());
        }
    }
}

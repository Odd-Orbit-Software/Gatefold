//! Write a preview PNG of each film and TV layout, in both orientations.
//!
//! cargo run --release -p gatefold-render --example video -- OUT_DIR [POSTER] [--paused] [--bare] [--long] [--panel=ID]
//!
//! The data is synthetic.

use gatefold_panel::PanelProfile;
use gatefold_render::nowplaying::ArtTone;
use gatefold_render::video::{Kind, Layout, Video, render};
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
        let bytes = std::fs::read(p).expect("poster");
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
    let film = Video {
        kind: Kind::Film,
        title: if long {
            "The Long Harbour and the Night of the Seven Lanterns".into()
        } else {
            "The Long Harbour".into()
        },
        show: None,
        season: None,
        episode: None,
        year: some("2024"),
        rating: some("15"),
        runtime_min: (!bare).then_some(131),
        art: art.clone(),
        service: "Plex".into(),
        paused: has("--paused"),
    };
    let episode = Video {
        kind: Kind::Episode,
        title: if long {
            "What the Water Remembered When the Flood Gate Opened".into()
        } else {
            "The Flood Gate".into()
        },
        show: Some("Marlow Fen".into()),
        season: some("2"),
        episode: some("5"),
        year: some("2023"),
        rating: some("12"),
        runtime_min: (!bare).then_some(52),
        art,
        service: "Jellyfin".into(),
        paused: has("--paused"),
    };
    for (v, vslug) in [(&film, "film"), (&episode, "tv")] {
        for (layout, slug) in [
            (Layout::Tube, "tube"),
            (Layout::OneSheet, "one-sheet"),
            (Layout::Rental, "rental"),
        ] {
            for (o, name) in [(Orientation::Landscape, "l"), (Orientation::Portrait, "p")] {
                let t = std::time::Instant::now();
                let frame = render(v, layout, &profile, o, ArtTone::default());
                let ms = t.elapsed().as_millis();
                let img = preview(&frame, &profile, o);
                let path = out.join(format!("{tag}-{vslug}-{slug}-{name}.png"));
                img.save(&path).expect("save");
                println!("{} {ms} ms", path.display());
            }
        }
    }
}

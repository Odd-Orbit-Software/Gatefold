//! Write a preview PNG of each now-playing layout, in both orientations.
//!
//! cargo run --release -p gatefold-render --example nowplaying -- OUT_DIR [COVER] [--paused] [--no-next]
//!
//! Without COVER, the layouts draw the item with no art. More options:
//!
//! - `--panel=MODEL`: a panel profile, for example `inky-impression-57-7colour`.
//! - `--size=WxH@INCHES`: a panel of this size with the Spectra 6 inks, for
//!   a size that has no profile yet. Example: `--size=800x480@7.3`.
//! - `--media=spoken` or `--media=video`: the kind of item.
//! - `--next=TITLE` and `--next-artist=NAME`: the next track.
//! - `--dither=gatefold`: the Gatefold dither method for the cover. The
//!   default is the Pimoroni method.
//!
//! A small panel has four layouts, so the example writes those four.

use gatefold_panel::PanelProfile;
use gatefold_render::nowplaying::{ArtTone, Layout, Media, Scene, Track, render};
use gatefold_render::{Orientation, decode, preview};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags: Vec<&String> = args.iter().filter(|a| a.starts_with("--")).collect();
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let out = std::path::Path::new(pos.first().expect("OUT_DIR"));
    std::fs::create_dir_all(out).expect("out dir");
    let opt = |name: &str| {
        flags
            .iter()
            .find_map(|f| f.strip_prefix(&format!("--{name}=")).map(str::to_string))
    };
    let mut profile = match opt("panel") {
        Some(id) => PanelProfile::by_id(&id).expect("a panel model"),
        None => PanelProfile::inky_impression_13(),
    };
    if let Some(size) = opt("size") {
        let (wh, inches) = size.split_once('@').expect("WxH@INCHES");
        let (w, h) = wh.split_once('x').expect("WxH@INCHES");
        profile.width = w.parse().expect("width");
        profile.height = h.parse().expect("height");
        profile.diagonal_in = inches.parse().expect("inches");
    }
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
    let long = flags.iter().any(|f| *f == "--long");
    let tag = opt("tag").map(|t| format!("{tag}-{t}")).unwrap_or(tag);
    let scene = Scene {
        now: Track {
            title: opt("title").unwrap_or_else(|| {
                if long {
                    "The Night We Drove All the Way to the Coast and Back Again".into()
                } else {
                    "Harbour Lights".into()
                }
            }),
            artist: Some(opt("artist").unwrap_or_else(|| {
                if long {
                    "Orla and the Late Ferries".into()
                } else {
                    "The Quiet Weather".into()
                }
            })),
            album: Some(opt("album").unwrap_or_else(|| "Songs for an Empty Pier".into())),
        },
        next: (!flags.iter().any(|f| *f == "--no-next")).then(|| Track {
            title: opt("next").unwrap_or_else(|| "Low Tide".into()),
            artist: Some(opt("next-artist").unwrap_or_else(|| "The Quiet Weather".into())),
            album: None,
        }),
        then: (!flags.iter().any(|f| *f == "--no-next")).then(|| Track {
            title: "Sea Glass".into(),
            artist: Some("Marlow Fen".into()),
            album: None,
        }),
        art,
        service: opt("service").unwrap_or_else(|| "Navidrome".into()),
        paused: flags.iter().any(|f| *f == "--paused"),
        media: match opt("media").as_deref() {
            Some("spoken") => Media::Spoken,
            Some("video") => Media::Video,
            _ => Media::Music,
        },
    };
    let only = opt("layout");
    let layouts: Vec<Layout> = Layout::for_panel(&profile)
        .iter()
        .copied()
        .filter(|l| {
            only.as_deref()
                .is_none_or(|o| o.split(',').any(|s| s == l.slug()))
        })
        .collect();
    for layout in layouts {
        for (o, name) in [(Orientation::Landscape, "l"), (Orientation::Portrait, "p")] {
            let t = std::time::Instant::now();
            let tone = match opt("dither").as_deref() {
                Some("gatefold") => ArtTone {
                    method: gatefold_render::Dither::FloydSteinberg,
                    lift: 0.0,
                },
                _ => ArtTone::default(),
            };
            let frame = render(&scene, layout, &profile, o, tone);
            let ms = t.elapsed().as_millis();
            let img = preview(&frame, &profile, o);
            let path = out.join(format!("{tag}-{}-{name}.png", layout.slug()));
            img.save(&path).expect("save");
            println!("{} {ms} ms", path.display());
        }
    }
}

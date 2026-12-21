//! Write a preview PNG of each now-playing layout, in both orientations.
//!
//! cargo run --release -p gatefold-render --example nowplaying -- OUT_DIR [COVER] [--paused] [--no-next]
//!
//! Without COVER, the layouts draw the item with no art.

use gatefold_panel::PanelProfile;
use gatefold_render::nowplaying::{ArtTone, Layout, Scene, Track, render};
use gatefold_render::{Orientation, decode, preview};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags: Vec<&String> = args.iter().filter(|a| a.starts_with("--")).collect();
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let out = std::path::Path::new(pos.first().expect("OUT_DIR"));
    std::fs::create_dir_all(out).expect("out dir");
    let profile = PanelProfile::inky_impression_13();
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
    let opt = |name: &str| {
        flags
            .iter()
            .find_map(|f| f.strip_prefix(&format!("--{name}=")).map(str::to_string))
    };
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
            title: "Low Tide".into(),
            artist: Some("The Quiet Weather".into()),
            album: None,
        }),
        then: (!flags.iter().any(|f| *f == "--no-next")).then(|| Track {
            title: "Sea Glass".into(),
            artist: Some("Marlow Fen".into()),
            album: None,
        }),
        art,
        service: "Navidrome".into(),
        paused: flags.iter().any(|f| *f == "--paused"),
        media: Default::default(),
    };
    for layout in Layout::ALL {
        for (o, name) in [(Orientation::Landscape, "l"), (Orientation::Portrait, "p")] {
            let t = std::time::Instant::now();
            let frame = render(&scene, layout, &profile, o, ArtTone::default());
            let ms = t.elapsed().as_millis();
            let img = preview(&frame, &profile, o);
            let path = out.join(format!("{tag}-{}-{name}.png", layout.slug()));
            img.save(&path).expect("save");
            println!("{} {ms} ms", path.display());
        }
    }
}

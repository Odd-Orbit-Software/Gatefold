//! Write a preview PNG of the address screen, in both orientations.
//!
//! cargo run --release -p gatefold-render --example address -- OUT_DIR [--panel=MODEL] [--size=WxH@INCHES] [--tag=NAME]
//!
//! `--size` gives a panel of this size with the Spectra 6 inks, for a size
//! that has no profile yet. Example: `--size=800x480@7.3`.

use gatefold_panel::PanelProfile;
use gatefold_render::address::{Address, render};
use gatefold_render::{Orientation, preview};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = std::path::Path::new(args.iter().find(|a| !a.starts_with("--")).expect("OUT_DIR"));
    std::fs::create_dir_all(out).expect("out dir");
    let opt = |name: &str| {
        args.iter()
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
    let tag = opt("tag").unwrap_or_else(|| "address".into());
    let a = Address {
        url: "http://192.168.100.200:8080".into(),
        other: Some("http://gatefold.local:8080".into()),
        minutes: 5,
    };
    for (o, name) in [(Orientation::Landscape, "l"), (Orientation::Portrait, "p")] {
        let frame = render(&a, &profile, o);
        let path = out.join(format!("{tag}-{name}.png"));
        preview(&frame, &profile, o).save(&path).expect("save");
        println!("{}", path.display());
    }
}

//! The `Pimoroni` dither must give the same pixels as Pimoroni's `inky`
//! 2.8.0, which uses Pillow's Floyd–Steinberg palette quantizer.
//!
//! The fixtures came from the owner's Pi on 2026-12-19, with Pillow 13.0.0:
//! `*-in.png` is the input. `*-pillow.png` is the result of
//! `Image.quantize(6, palette=<inky palette at saturation 0.5>,
//! dither=FLOYDSTEINBERG)`, written with the same palette colours. The inputs
//! are synthetic test images (a colour chart and a plasma pattern).

use gatefold_panel::PanelProfile;
use gatefold_render::{Dither, dither};

fn check(name: &str) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    let input = image::open(format!("{dir}/pimoroni-{name}-in.png"))
        .unwrap()
        .to_rgb8();
    let expected = image::open(format!("{dir}/pimoroni-{name}-pillow.png"))
        .unwrap()
        .to_rgb8();
    let profile = PanelProfile::inky_impression_13();
    let frame = dither(&input, &profile.palette, Dither::Pimoroni);
    let mut differing = 0;
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let got = profile.rgb(frame.get(x, y)).unwrap();
            if got != expected.get_pixel(x, y).0 {
                differing += 1;
            }
        }
    }
    assert_eq!(
        differing, 0,
        "{name}: {differing} pixels differ from Pillow"
    );
}

#[test]
fn chart_matches_pillow() {
    check("chart");
}

#[test]
fn plasma_matches_pillow() {
    check("plasma");
}

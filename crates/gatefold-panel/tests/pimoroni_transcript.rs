//! Each driver must send exactly what Pimoroni's driver sends.
//!
//! The fixtures were recorded on the owner's Pis with inky 2.8.0, with fake
//! GPIO and SPI (the panel was not used):
//!
//! - `fixtures/el133uf1-pimoroni-2.8.0.json`, with
//!   `tools/reference/capture_inky_transcript.py`.
//! - `fixtures/uc8159-*-pimoroni-2.8.0.json`, and the files for the
//!   AC073TC1A, the E640 and the E673, with
//!   `tools/reference/capture_inky_one_controller.py`.
//!
//! This test runs the Rust driver on a [`RecordingHal`] and compares the two
//! sequences:
//!
//! - Consecutive SPI writes are joined, because Python sends a whole buffer in
//!   one call and Rust sends 4096-byte chunks. Chip select stays low across
//!   the chunks, so the panel sees the same bytes.
//! - Writes longer than 64 bytes are compared by length and SHA-256.
//! - Busy-polling sleeps are removed, because their number depends on
//!   timing, not on the protocol. For the EL133UF1 they are 10 ms and 100 ms
//!   on the two sides. For the UC8159 they are 2 ms and 10 ms in Rust, and
//!   `busy_wait` events in the fixture: there the Rust driver follows the
//!   busy line where Pimoroni sleeps for a fixed time.

use gatefold_panel::hal::{Event, RecordingHal};
use gatefold_panel::{
    Ac073tc1a, Colour, E6xx, El133uf1, IndexedFrame, Panel, PanelProfile, RefreshSpeed, Uc8159,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FIXTURE: &str = include_str!("fixtures/el133uf1-pimoroni-2.8.0.json");
const UC8159_57: &str = include_str!("fixtures/uc8159-600x448-pimoroni-2.8.0.json");
const UC8159_4: &str = include_str!("fixtures/uc8159-640x400-pimoroni-2.8.0.json");
const AC073TC1A: &str = include_str!("fixtures/ac073tc1a-800x480-pimoroni-2.8.0.json");
const E640: &str = include_str!("fixtures/e640-600x400-pimoroni-2.8.0.json");
const E673: &str = include_str!("fixtures/e673-800x480-pimoroni-2.8.0.json");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn spi_event(data: &[u8]) -> Value {
    if data.len() <= 64 {
        json!({"op": "spi", "data": hex(data)})
    } else {
        json!({"op": "spi", "len": data.len(), "sha256": hex(&Sha256::digest(data))})
    }
}

fn normalise(events: &[Event]) -> Vec<Value> {
    normalise_without(events, &[10, 100])
}

/// `polls`: the sleeps, in milliseconds, of the busy polls of the driver.
fn normalise_without(events: &[Event], polls: &[u128]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut spi: Option<Vec<u8>> = None;
    for e in events {
        match e {
            Event::Spi(d) => spi.get_or_insert_with(Vec::new).extend_from_slice(d),
            other => {
                if let Some(d) = spi.take() {
                    out.push(spi_event(&d));
                }
                match other {
                    Event::Set { line, high } => out
                        .push(json!({"op": "gpio", "pin": line.name(), "level": u8::from(*high)})),
                    Event::Sleep(d) => {
                        let ms = d.as_millis();
                        if !polls.contains(&ms) {
                            out.push(json!({"op": "sleep", "ms": ms}));
                        }
                    }
                    Event::Spi(_) => unreachable!(),
                }
            }
        }
    }
    if let Some(d) = spi.take() {
        out.push(spi_event(&d));
    }
    out
}

fn frame() -> IndexedFrame {
    IndexedFrame::reference_pattern(1600, 1200, &Colour::SPECTRA6)
}

#[test]
fn reference_frame_matches_python() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let digest = hex(&Sha256::digest(frame().pixels()));
    assert_eq!(digest, fixture["frame_sha256"].as_str().unwrap());
}

#[test]
fn driver_sequence_matches_pimoroni_for_every_speed() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for (name, speed) in [
        ("NORMAL", RefreshSpeed::Normal),
        ("MEDIUM", RefreshSpeed::Medium),
        ("FAST", RefreshSpeed::Fast),
    ] {
        let mut panel = El133uf1::new(RecordingHal::default());
        let stats = panel.show(&frame(), speed).unwrap();
        assert!(stats.warnings.is_empty(), "{name}: {:?}", stats.warnings);
        let ours = normalise(&panel.into_hal().events);
        let theirs = fixture["speeds"][name].as_array().unwrap();
        assert_eq!(ours.len(), theirs.len(), "{name}: event count");
        for (i, (a, b)) in ours.iter().zip(theirs).enumerate() {
            assert_eq!(a, b, "{name}: event {i} differs");
        }
    }
}

#[test]
fn uc8159_sequence_matches_pimoroni_for_each_size() {
    for (text, profile) in [
        (UC8159_57, PanelProfile::inky_impression_57()),
        (UC8159_4, PanelProfile::inky_impression_4()),
    ] {
        let name = profile.id;
        let fixture: Value = serde_json::from_str(text).unwrap();
        let frame = IndexedFrame::reference_pattern(profile.width, profile.height, &Colour::ACEP7);

        // The fixture frame holds native codes. Translate ours to compare.
        let lut = profile.native_codes();
        let native: Vec<u8> = frame
            .pixels()
            .iter()
            .map(|&c| lut[c as usize].unwrap())
            .collect();
        assert_eq!(
            hex(&Sha256::digest(&native)),
            fixture["frame_sha256"].as_str().unwrap(),
            "{name}: frame"
        );

        let mut panel = Uc8159::new(RecordingHal::default(), profile).unwrap();
        let stats = panel.show(&frame, RefreshSpeed::Normal).unwrap();
        assert!(stats.warnings.is_empty(), "{name}: {:?}", stats.warnings);
        let ours = normalise_without(&panel.into_hal().events, &[2, 10]);
        let theirs: Vec<&Value> = fixture["speeds"]["NORMAL"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["op"] != "busy_wait")
            .collect();
        assert_eq!(ours.len(), theirs.len(), "{name}: event count");
        for (i, (a, b)) in ours.iter().zip(theirs).enumerate() {
            assert_eq!(a, b, "{name}: event {i} differs");
        }
    }
}

#[test]
fn uc8159_waits_where_pimoroni_waits() {
    // Pimoroni waits after the reset, after PON, after DRF and after POF.
    let fixture: Value = serde_json::from_str(UC8159_57).unwrap();
    let waits: Vec<u64> = fixture["speeds"]["NORMAL"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["op"] == "busy_wait")
        .map(|e| e["ms"].as_u64().unwrap())
        .collect();
    assert_eq!(waits, [1000, 200, 32000, 200]);
}

/// The frame of a fixture for `profile`, and a check of its hash. The
/// fixture frame holds native codes.
fn fixture_frame(profile: &PanelProfile, fixture: &Value) -> IndexedFrame {
    let frame = IndexedFrame::reference_pattern(profile.width, profile.height, &profile.colours());
    let lut = profile.native_codes();
    let native: Vec<u8> = frame
        .pixels()
        .iter()
        .map(|&c| lut[c as usize].unwrap())
        .collect();
    assert_eq!(
        hex(&Sha256::digest(&native)),
        fixture["frame_sha256"].as_str().unwrap(),
        "{}: frame",
        profile.id
    );
    frame
}

/// Compare the events of a driver with one speed of a fixture. The busy
/// waits are not part of the comparison.
fn assert_same(name: &str, events: &[Event], theirs: &Value) {
    let ours = normalise_without(events, &[2, 10]);
    let theirs: Vec<&Value> = theirs
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["op"] != "busy_wait")
        .collect();
    assert_eq!(ours.len(), theirs.len(), "{name}: event count");
    for (i, (a, b)) in ours.iter().zip(theirs).enumerate() {
        assert_eq!(a, b, "{name}: event {i} differs");
    }
}

fn busy_waits(events: &Value) -> Vec<u64> {
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["op"] == "busy_wait")
        .map(|e| e["ms"].as_u64().unwrap())
        .collect()
}

#[test]
fn ac073tc1a_sequence_matches_pimoroni() {
    let profile = PanelProfile::inky_impression_73();
    let fixture: Value = serde_json::from_str(AC073TC1A).unwrap();
    let frame = fixture_frame(&profile, &fixture);
    let mut panel = Ac073tc1a::new(RecordingHal::default(), profile).unwrap();
    let stats = panel.show(&frame, RefreshSpeed::Normal).unwrap();
    assert!(stats.warnings.is_empty(), "{:?}", stats.warnings);
    let theirs = &fixture["speeds"]["NORMAL"];
    assert_same("ac073tc1a", &panel.into_hal().events, theirs);
    // The fixed waits of the driver are the waits of Pimoroni.
    assert_eq!(busy_waits(theirs), [1000, 400, 45000, 400]);
}

#[test]
fn e640_and_e673_sequences_match_pimoroni_for_every_speed() {
    for (text, profile, waits) in [
        (
            E640,
            PanelProfile::inky_impression_4_spectra(),
            vec![300, 300, 40000, 300],
        ),
        (
            E673,
            PanelProfile::inky_impression_73_spectra(),
            vec![300, 300, 40000, 300, 300],
        ),
    ] {
        let fixture: Value = serde_json::from_str(text).unwrap();
        let frame = fixture_frame(&profile, &fixture);
        for (name, speed) in [
            ("NORMAL", RefreshSpeed::Normal),
            ("MEDIUM", RefreshSpeed::Medium),
            ("FAST", RefreshSpeed::Fast),
        ] {
            let what = format!("{} {name}", profile.id);
            let mut panel = E6xx::new(RecordingHal::default(), profile.clone()).unwrap();
            let stats = panel.show(&frame, speed).unwrap();
            assert!(stats.warnings.is_empty(), "{what}: {:?}", stats.warnings);
            let theirs = &fixture["speeds"][name];
            assert_same(&what, &panel.into_hal().events, theirs);
            assert_eq!(busy_waits(theirs), waits, "{what}");
        }
        // The speeds are different sequences: the test compares three of them.
        assert_ne!(fixture["speeds"]["NORMAL"], fixture["speeds"]["FAST"]);
    }
}

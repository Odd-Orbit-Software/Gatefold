//! The EL133UF1 driver must send exactly what Pimoroni's driver sends.
//!
//! `fixtures/el133uf1-pimoroni-2.8.0.json` was recorded on the owner's Pi with
//! `tools/reference/capture_inky_transcript.py` and inky 2.8.0, with fake GPIO
//! and SPI (the panel was not used). This test runs the Rust driver on a
//! [`RecordingHal`] and compares the two sequences:
//!
//! - Consecutive SPI writes are joined, because Python sends a whole buffer in
//!   one call and Rust sends 4096-byte chunks. Chip select stays low across
//!   the chunks, so the panel sees the same bytes.
//! - Writes longer than 64 bytes are compared by length and SHA-256.
//! - Busy-polling sleeps (10 ms and 100 ms) are removed from both sides,
//!   because their number depends on timing, not on the protocol.

use gatefold_panel::hal::{Event, RecordingHal};
use gatefold_panel::{El133uf1, IndexedFrame, Panel, RefreshSpeed};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FIXTURE: &str = include_str!("fixtures/el133uf1-pimoroni-2.8.0.json");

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
                        if ms != 10 && ms != 100 {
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
    IndexedFrame::reference_pattern(1600, 1200)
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

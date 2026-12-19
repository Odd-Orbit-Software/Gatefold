# Changelog

## Unreleased

### Added

- Rust workspace (edition 2024, Rust 1.96) with two crates:
  - `gatefold-panel`: panel profiles, EEPROM detection, the EL133UF1 driver
    for the Inky Impression 13.3" and a PNG simulator.
  - `gatefold`: the command-line program. It has two commands for milestone 1:
    - `gatefold panel info` reads the HAT EEPROM and shows the selected
      profile.
    - `gatefold panel test` shows a test pattern at a selected refresh speed
      and prints the times. With `--simulator FILE.png`, it writes a PNG and
      does not use the panel.
- A test that compares the EL133UF1 driver with the Pimoroni `inky` 2.8.0
  driver. The fixture is a record of the Pimoroni driver on the owner's Pi,
  with fake GPIO and SPI. The test covers the three refresh speeds and checks
  each pin change and each byte, including the two image halves.
- `tools/reference/capture_inky_transcript.py`, which makes that fixture.
- `scripts/check.sh` (format, clippy, tests), `scripts/build-pi.sh` and
  `scripts/aarch64-zig-cc` (cross-compile for the Pi with Zig).
- `THIRD-PARTY-NOTICES.md` with the Pimoroni MIT notice.

### Checks

- Desktop: `sh scripts/check.sh` passes (11 tests).
- Pi (2026-12-19, Pi Zero 2 W, Inky Impression 13.3", `display_variant` 21):
  - `gatefold panel info` reads the EEPROM correctly.
  - `gatefold panel test --pattern bands --speed fast` shows the six colour
    bands. Times: setup 0.33 s, transfer 0.78 s, refresh 7.81–14.32 s.
  - The release binary for the Pi is 910 KB.

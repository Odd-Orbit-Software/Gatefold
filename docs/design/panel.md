# Panel crate design

The `gatefold-panel` crate contains all the code that knows about e-paper
hardware. Other crates use its types, but this crate uses no other Gatefold
crate.

## Types

| Type | Purpose |
|---|---|
| `Colour` | One of the six Spectra 6 colours. The value is the native code of the controller: black 0, white 1, yellow 2, red 3, blue 5, green 6. The panel does not use code 4 |
| `IndexedFrame` | One byte for each pixel, row by row. Each byte is a native colour code |
| `PanelProfile` | Size, palette, buttons, EEPROM variants, refresh times and warm window of one panel model |
| `RefreshSpeed` | NORMAL, MEDIUM or FAST. Each speed has a value for the PLL register (0x30) |
| `Panel` | The trait for a panel: `profile()` and `show(frame, speed)` |
| `El133uf1<H: Hal>` | The driver for the Inky Impression 13.3" |
| `Simulator` | A `Panel` that writes a PNG file in the colours of the profile |
| `PanelWorker` | The thread that owns a `Panel`, with one slot for the next frame |

## Hardware layer

The driver does not call GPIO or SPI directly. It uses the `Hal` trait:

```rust
pub trait Hal {
    fn set(&mut self, line: Line, high: bool) -> Result<(), PanelError>; // cs0, cs1, dc, reset
    fn busy(&mut self) -> Result<bool, PanelError>;                       // true while busy
    fn spi_write(&mut self, data: &[u8]) -> Result<(), PanelError>;      // 4096 bytes at most
    fn sleep(&mut self, d: Duration);
}
```

There are two implementations:

- `LinuxHal` uses the GPIO character device (`gpiocdev`) and `spidev`. It
  claims the lines with the same idle levels as the Pimoroni driver: chip
  selects high, DC low, reset high, busy as input with pull-up.
- `RecordingHal` records each action and never waits. Tests use it.

## Driver sequence

The sequence is the same as in `inky_el133uf1.py` of Pimoroni `inky` 2.8.0
(MIT licence, notice in `THIRD-PARTY-NOTICES.md`). For each refresh, the
driver does these steps:

1. **Reset:** set reset low for 30 ms, then high. Wait 300 ms. Wait until the
   panel is not busy (1 s at most).
2. **Init:** send 21 register writes. Each write goes to controller 0,
   controller 1 or the two. The PLL write sets the speed.
3. **Transfer:** pack the frame (below). Send DTM (0x10) with the first half to
   controller 0, and DTM with the second half to controller 1.
4. **Power on:** send PON (0x04). Wait until the panel is not busy (1 s at
   most).
5. **Refresh:** send DRF (0x12). Wait until the panel is busy, then wait until
   it is not busy (65 s at most). Do not send other commands during this
   time. Pimoroni says that a POF during a refresh can latch the panel into a
   fault.
6. **Power off:** send POF (0x02). Wait until the panel is not busy (1 s at
   most).

A timeout does not stop the refresh. The driver adds a warning to
`RefreshStats`, as the Pimoroni driver does.

For each command, the driver does these steps:

1. Set the chip select of each target controller low.
2. Set DC low and send the command byte.
3. If the command has data, set DC high and send the data.
4. Set the two chip selects high and DC low.

The driver divides large data into writes of 4096 bytes, because this is the
default buffer size of the kernel `spidev` driver. The chip selects stay low across these writes, so the
controller receives one continuous block.

### Frame packing

```
frame (1600 × 1200)  ──turn 90° clockwise──▶  panel (1200 columns × 1600 rows)
                                                │
                     columns 0–599 ─────────────┼──▶ controller 0 (CS0, BCM 26)
                     columns 600–1199 ──────────┴──▶ controller 1 (CS1, BCM 16)
```

- Each half is 600 columns × 1600 rows, row by row.
- Two pixels go in each byte, the first pixel in the high nibble.
- Each controller receives 480,000 bytes.
- The first byte for controller 0 contains the frame pixels (0, 1199) and
  (0, 1198): the bottom-left corner of the frame.

## Test against the Pimoroni driver

`tools/reference/capture_inky_transcript.py` runs the Pimoroni driver with
fake GPIO and SPI objects, so it does not use the panel. It records each pin
change, each SPI write and each sleep, for each speed. We ran it on the
owner's Pi on 2026-12-19 and stored the result in
`crates/gatefold-panel/tests/fixtures/el133uf1-pimoroni-2.8.0.json`.

The test `pimoroni_transcript.rs` runs the Rust driver on a `RecordingHal`
with the same frame, and compares the two records. Before the comparison, it
changes the two records in these ways:

- It joins consecutive SPI writes. Python sends a full buffer in one call, but
  Rust sends blocks of 4096 bytes.
- It compares writes longer than 64 bytes by length and SHA-256.
- It removes the sleeps of the busy polls (10 ms and 100 ms). Their number
  depends on time, not on the protocol.

The test passes for the three speeds. This includes the two image halves of
480,000 bytes.

## Warm and cold refresh times

The panel refreshes faster when the previous refresh finished a short time
before. The profile stores two times for each speed, and a warm window:

| Speed | Cold (idle 40 s or more) | Warm (idle 20 s or less) |
|---|---|---|
| NORMAL | 26.13 s | 18.72 s |
| MEDIUM | 22.82 s | 12.51 s |
| FAST | 14.31 s | 7.61 s |

`PanelProfile::expected_refresh(speed, idle)` returns the warm time if `idle`
is 20 s or less, and the cold time in all other conditions. The driver resets
and powers off the panel after each refresh in the two conditions. Thus the
difference comes from the panel or its controller. We do not know the cause.

## Panel worker

`PanelWorker::spawn(panel, on_report)` starts a thread that owns the panel.

```
 submit(ShowRequest) ──▶ [ one slot ] ──▶ worker thread ──▶ Panel::show
                             ▲                 │
       a newer request replaces│                 └──▶ on_report(RefreshReport)
       a request that did not start
```

- **One slot:** `submit` puts the request in the slot. If a request is already
  in the slot, `submit` replaces it and returns the old id. A refresh in
  progress always completes.
- **Start time:** the worker does not start a request before its `not_before`
  time. A new request replaces a delayed request immediately.
- **Same content:** the worker keeps the hash of the frame on the panel. If a
  new frame has the same hash, the worker does not do a refresh. The report
  says `Skipped`. After an error, the worker forgets the hash, so the next
  frame always goes to the panel.
- **Report:** after each request, the worker calls `on_report`. The report
  contains:
  - the id, the hash and the speed
  - the start and end times, and the idle time before the refresh
  - the result: `Shown`, `Skipped` or `Failed`

  The idle time lets the caller learn the warm and cold times.
- **Shutdown:** `shutdown` waits for a refresh in progress, then stops. It
  drops the request in the slot.

The worker uses only `std` threads. It does not depend on tokio. The callback
can send the report into any channel.

## Simulator

The simulator converts each frame to RGB with the palette of the profile, and
writes a PNG file. It writes to a temporary file first and then renames it, so
a reader never sees a half-written file. When `realistic_timing` is on, it
waits for the expected refresh time (warm or cold).

The palette is a placeholder: the Pimoroni mix of its saturated and
desaturated palettes at 0.5. We will measure the real palette from a daylight
photo of the panel.

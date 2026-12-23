# Panel crate design

The `gatefold-panel` crate contains all the code that knows about e-paper
hardware. Other crates use its types, but this crate uses no other Gatefold
crate.

## Types

| Type | Purpose |
|---|---|
| `Colour` | One of the seven inks. The value is the Gatefold code: black 0, white 1, yellow 2, red 3, orange 4, blue 5, green 6 |
| `IndexedFrame` | One byte for each pixel, row by row. Each byte is a Gatefold colour code |
| `PanelProfile` | Size, driver, palette, buttons, EEPROM variants, refresh times and warm window of one panel model |
| `RefreshSpeed` | NORMAL, MEDIUM or FAST. Each speed has a value for the PLL register (0x30). A panel with one speed ignores it |
| `Panel` | The trait for a panel: `profile()` and `show(frame, speed)` |
| `El133uf1<H: Hal>` | The driver for the Inky Impression 13.3" |
| `Uc8159<H: Hal>` | The driver for the 7-colour Inky Impression 5.7" and 4" |
| `Simulator` | A `Panel` that writes a PNG file in the colours of the profile |
| `PanelWorker` | The thread that owns a `Panel`, with one slot for the next frame |

## Panels and colours

| Profile id | Panel | Size (px) | Inks | Driver | EEPROM variants | Tested on a panel |
|---|---|---|---|---|---|---|
| `inky-impression-13-spectra6` | Inky Impression 13.3" | 1600 × 1200 | Spectra 6 | `El133uf1` | 21, 27 | Yes |
| `inky-impression-57-7colour` | Inky Impression 5.7" | 600 × 448 | 7 colours | `Uc8159` | 14 | Yes |
| `inky-impression-4-7colour` | Inky Impression 4" (first model) | 640 × 400 | 7 colours | `Uc8159` | 15, 16 | No |
| `inky-impression-73-7colour` | Inky Impression 7.3" (first model) | 800 × 480 | 7 colours | `Ac073tc1a` | 20 | No |
| `inky-impression-4-spectra6` | Inky Impression 4.0" | 600 × 400 | Spectra 6 | `E6xx` | 25 | No |
| `inky-impression-73-spectra6` | Inky Impression 7.3" | 800 × 480 | Spectra 6 | `E6xx` | 22, 26 | No |

The project has a 13.3" panel and a 5.7" panel. For the other four
panels, the only check is the transcript test (below): the driver sends
the same bytes as the Pimoroni driver. The plan is in
[more-panels.md](../planning/more-panels.md).

The palettes are the palettes of the Pimoroni drivers. The 7.3" panel
with 7 colours has a palette that is different from the palette of the
5.7" panel. The small Spectra 6 panels use the palette of the 13.3"
panel. Their refresh times in the profile are the times of the 13.3"
panel: nobody measured them on a small panel.

The EEPROM gives the display variant, and the variant selects the profile.
The EEPROM of the owner's 5.7" board gives a height of 447. The panel has
448 rows, so Gatefold does not use the size from the EEPROM.

A Spectra 6 panel has six inks. A 7-colour (ACeP) panel has the same six
and orange. The controllers do not use the same codes:

| Ink | Gatefold code | Spectra 6 code | 7-colour code |
|---|---|---|---|
| Black | 0 | 0 | 0 |
| White | 1 | 1 | 1 |
| Yellow | 2 | 2 | 5 |
| Red | 3 | 3 | 4 |
| Orange | 4 | none | 6 |
| Blue | 5 | 5 | 3 |
| Green | 6 | 6 | 2 |

- A frame and a `.gfb` file hold Gatefold codes. These are the Spectra 6
  codes plus orange, so the frame files of version 1.5.0 stay valid.
- Each palette entry of a profile has the native code of its ink. The
  UC8159 driver translates each pixel when it packs the frame.
- A driver refuses a frame that contains an ink that its panel does not
  have.

`gatefold_panel::open(profile)` opens the driver of a profile with the
wiring of its HAT:

| Line | 13.3" (BCM) | Each smaller panel (BCM) |
|---|---|---|
| Chip select 0 | 26 | 8 |
| Chip select 1 | 16 | none |
| DC | 22 | 22 |
| Reset | 27 | 27 |
| Busy | 17 | 17 |
| Buttons A, B, C, D | 5, 6, 25, 24 | 5, 6, 16, 24 |

The SPI clock is 10 MHz for the Spectra 6 panels, 5 MHz for the
AC073TC1A and 3 MHz for the UC8159. We measured the buttons of the small
HAT on the 5.7" board only.

On the small HATs, BCM 16 is button C. The driver for a small panel
does not claim BCM 16. If it set this line high as an output, a push of
button C would connect the output to ground.

The overlay `spi0-0cs` is necessary for each panel. It keeps the kernel
SPI driver away from BCM 8.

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

## EL133UF1 driver sequence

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

## UC8159 driver sequence

The sequence is the same as in `inky_uc8159.py` of Pimoroni `inky` 2.8.0,
but the driver uses the busy line in a different way (below). For each
refresh, the driver does these steps:

1. **Reset:** set reset low for 100 ms, then high. Wait 100 ms. Wait until
   the panel is not busy (1 s at most).
2. **Init:** send 10 register writes. TRES gives the size of the panel. PSR
   gives the resolution setting: 3 for 600 × 448 and 2 for 640 × 400.
3. **Transfer:** pack the frame and send DTM1 (0x10).
4. **Power on:** send PON (0x04). Wait for the busy pulse.
5. **Refresh:** send DRF (0x12). Wait until the panel is busy (300 ms at
   most), then wait until it is not busy (60 s at most).
6. **Power off:** send POF (0x02). Wait for the busy pulse.

Each command byte and each data block has its own chip-select pulse. The
frame is not turned. Two pixels go in each byte, the first pixel in the
high nibble, as native codes. The 5.7" frame is 134,400 bytes.

The panel has one speed. The driver ignores the speed of a request.

### Busy line

On the owner's 5.7" panel, the busy line goes low about 15 ms after PON,
DRF and POF. We measured these times on 2026-12-22, with a poll each 2 ms:

| After | Busy starts | Busy ends |
|---|---|---|
| PON | 17 ms | 53 ms |
| DRF | 15 ms | 38.88 s |
| POF | 15 ms | 75 ms |

The Pimoroni driver reads the line one time, immediately after the
command. The line is still high then. Thus the Pimoroni driver always
sleeps for a fixed time: 0.2 s after PON and POF, and 32 s after DRF. It
then sends POF about 7 s before the refresh ends.

The Gatefold driver does these steps after each of the three commands:

1. It polls each 2 ms until the line is low (300 ms at most).
2. It polls each 10 ms until the line is high again.

If the line does not go low after DRF, the driver adds a warning to
`RefreshStats`, because no refresh started. After PON and POF, a pulse
that the driver did not see is not a fault.

On 2026-12-22, we measured five refreshes of the owner's 5.7" panel with
the Gatefold driver. Four took 38.85 s. One took 33.91 s: it started
immediately after the previous refresh. The profile uses 38.9 s for the
warm and the cold condition.

## AC073TC1A, E640 and E673 drivers

These three drivers are not tested on a panel. Each one sends the
sequence of its Pimoroni driver (`inky_ac073tc1a.py`, `inky_e640.py` and
`inky_e673.py` of `inky` 2.8.0).

**AC073TC1A** (7.3", 7 colours):

1. **Reset:** two low pulses of 100 ms.
2. **Init:** 19 register writes.
3. **Transfer, power on, refresh, power off:** DTM (0x10), PON (0x04),
   DRF (0x12) and POF (0x02), as for the UC8159.

Each command byte and each data block has its own chip-select pulse. The
frame is 192,000 bytes. The panel has one speed.

**E640 and E673** (4.0" and 7.3", Spectra 6). `E6xx` drives the two
controllers, because they use the same commands:

1. **Reset:** one low pulse of 30 ms. Wait 30 ms.
2. **Init:** 13 register writes. PLL (0x30) sets the speed, with the
   values of the EL133UF1.
3. **Transfer:** DTM1 (0x10).
4. **Power on:** PON (0x04).
5. **Refresh:** BTST2 (0x06), then DRF (0x12).
6. **Power off:** POF (0x02). The E673 also gets PSR (0x00) after POF.

A command and its data are in one chip-select pulse. The differences
between the two controllers:

- The 4.0" panel is a portrait panel of 400 × 600. The driver turns the
  frame: the first row for the controller is the left column of the
  frame, from the bottom to the top.
- The last byte of BTST2 before the refresh is 0x47 for the E640 and 0x49
  for the E673.

### Busy line of the three drivers

Nobody measured the busy line of these panels. The Pimoroni drivers read
the line one time after a command. If the line is high then, they sleep
for a fixed time. After DRF, this time is 40 s for the E640 and the E673,
and 45 s for the AC073TC1A.

The Gatefold drivers use `busy.rs`:

1. After DRF, the driver polls each 2 ms until the line is low (1 s at
   most).
2. If the line goes low, the driver polls each 10 ms until the line is
   high again (60 s at most).
3. If the line does not go low, the driver waits for the fixed time of
   the Pimoroni driver. It adds a warning to `RefreshStats`.

After the reset, PON and POF, the driver looks for a busy pulse. It looks
for the fixed time of the Pimoroni driver (0.3 s to 1 s). Thus each wait is as
long as the panel needs, and not longer than the wait of the Pimoroni
driver.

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

`tools/reference/capture_inky_one_controller.py` does the same for the
Pimoroni drivers of the panels with one controller. It also replaces the
busy wait of the driver with a `busy_wait` event. We ran it on the owner's
second Pi on 2026-12-22 for the two UC8159 sizes. The results are in
`crates/gatefold-panel/tests/fixtures/uc8159-*-pimoroni-2.8.0.json`.

For the UC8159, the test removes the `busy_wait` events of the fixture and
the poll sleeps of the Rust driver (2 ms and 10 ms). It compares all other
events: each pin change, each SPI write and the two reset sleeps. The test
passes for 600 × 448 and for 640 × 400. A second test checks that the
Pimoroni driver waits in the same four places as the Gatefold driver.

We ran the same tool on 2026-12-22 for the AC073TC1A, the E640 and the
E673. The results are in `ac073tc1a-800x480-pimoroni-2.8.0.json`,
`e640-600x400-pimoroni-2.8.0.json` and `e673-800x480-pimoroni-2.8.0.json`.
The test passes for the AC073TC1A, and for the three speeds of the E640
and of the E673. For the E640, this includes the turned frame of 120,000
bytes. The test also checks that the fixed waits of the Gatefold drivers
are the waits of the Pimoroni drivers.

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

The palette of each profile is a placeholder: the Pimoroni mix of its
saturated and desaturated palettes at 0.5. We will measure the real palette
from a daylight photo of the panel.

`--panel MODEL` selects the profile of the simulator. The default is the
13.3" profile. `gatefold panel list` prints the models.

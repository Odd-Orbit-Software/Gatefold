# Gatefold plan

Drafted 2026-12-18. Agreed decisions are in §10. Open questions are in §11.

## 1. What it is

A photo frame that turns into a record sleeve or film poster. It has two modes:

- **Photos (idle):** cycle through photos uploaded from the web UI.
- **Now playing:** when a linked account is playing something, show it:
  - **Music:** album art, artist, title and album, plus "up next" where the
    service provides it.
  - **Video (Jellyfin, Plex):** the poster, the title, and series, season and
    episode for TV, plus up next where available.

The owner links any number of accounts, including several from the same
service (two Spotify users, two Navidrome servers). They drag the accounts into
priority order. The highest-priority account that is playing wins the screen.

**Audience:** a public Odd Orbit release for makers, tinkerers and developers,
not the general public. That means:
- **Documentation:** clear docs and a simulator that runs on a desktop.
- **Automation and contributions:** a documented JSON API, a provider
  interface contributors can implement, and panel profiles so other Inky sizes
  can be added.
- **Polish:** the UI can assume some technical comfort. For example, creating
  a Spotify app is acceptable.

It deliberately does much less than Paperphase: no layout editor, plugins,
pages or components.

## 2. Hardware and its limits

The owner's board is a **pre-November-2025 13.3" Inky Impression (side-mounted
buttons)**. Pimoroni's driver tables list only Spectra 6 variants for the 13.3"
(EEPROM display IDs 21 and 27, both "Spectra 6 13.3 1600 x 1200 (EL133UF1)").
No 7-colour 13.3" exists, so the panel is assumed to be Spectra 6. Milestone 0
records the actual EEPROM ID (21 or 27) to confirm this.

| | |
|---|---|
| Panel | Inky Impression 13.3", E Ink Spectra 6, EL133UF1 controller (two controllers, one per half) |
| Resolution | 1600 × 1200 (4:3). Landscape and portrait |
| Colours | 6: black, white, yellow, red, blue, green (driver codes 0, 1, 2, 3, 5, 6) |
| Refresh | ~12 s panel time; Pimoroni quotes 20–35 s per real-world cycle. No partial refresh used |
| Board | Raspberry Pi Zero 2 W, 512 MB RAM |
| Buttons | 4 (A–D). Pins to confirm on this board: BCM 16 is the 13.3"'s second chip select, so the older button map (5, 6, 16, 24) can't be right here |

A **panel profile** (`width`, `height`, `palette` as measured colours plus
driver codes, `typical_refresh`, `driver`, button pins) is chosen at startup
from the EEPROM display ID, with a manual override in settings. The renderer,
ditherer, frame format and refresh policy read everything from the profile.
Gatefold ships the 13.3" profile. Other Inky panels (7.3" Spectra 6, older
7-colour boards) are left for contributors, because each needs its own
controller driver.

What follows from this:

- **Every change costs a full refresh of about 30 s.** The screen is a
  slideshow of states, not a live display. Rapid skipping must collapse into
  one refresh of the latest state (see §5.3).
- **Image quality depends on dithering.** Six colours need good error diffusion
  against the panel's *measured* colours, not the nominal RGB values. This is
  the biggest quality factor and gets its own milestone.
- **RAM is tight.** Phone photos are 12–48 MP. Process each photo once, at
  upload time, into ready-to-display frames, so the slideshow just streams a
  stored buffer. Photos are processed one at a time, in a queue.

## 3. Architecture

Same stack as Paperphase so knowledge and tooling carry over: a single Rust
binary (axum + tokio), a small embedded TypeScript web UI, and a systemd unit
on Raspberry Pi OS Lite.

```
┌───────────────────────── gatefold (one process) ──────────────────────────┐
│                                                                           │
│  Web UI + JSON API (axum)        Providers (one task per account)         │
│   ├ Photos: upload/delete         ├ spotify   ├ subsonic  ├ jellyfin      │
│   ├ Services: link, reorder       ├ plex      └ lastfm / listenbrainz     │
│   ├ Now: preview of panel                │ Playback                       │
│   └ Settings                             ▼                                │
│                                 Arbiter (priority + grace rules)          │
│  Photo pipeline (queued)                 │ desired Scene                  │
│   upload → decode → orient               ▼                                │
│   → crop/fit → dither → frames  Scene renderer (layout, fonts, dither)    │
│                                          │ indexed frame (from profile)   │
│                                          ▼                                │
│                                 Display worker (coalescing, timing)       │
│                                   ├ el133uf1 driver (Rust, Pi)            │
│                                   └ simulator (PNG, desktop)              │
└───────────────────────────────────────────────────────────────────────────┘
```

### Crates

- `gatefold`: binary, HTTP server, scheduler, providers, display worker.
- `gatefold-render`: layout, text (fontdue), resizing, palette and dithering.
  It is pure, with no I/O, so it can be tested on the desktop and in the browser preview.
- `gatefold-core`: state types, the priority arbiter, config and storage.
- `gatefold-panel`: panel profiles, EEPROM detection and controller drivers
  (`spidev` + `gpiocdev`, I²C for the EEPROM). It is a separate crate so the
  driver can be tested on its own and reused.

### Display driver: native Rust

Porting Pimoroni's `inky_el133uf1.py` (MIT) is a small job, estimated at about
300–400 lines of Rust and 1–2 days, most of it spent testing on the hardware.
Gatefold does all the image work itself, so the port is only the hardware
sequence:

- **SPI:** `/dev/spidev0.0` at 10 MHz. The two controllers are selected by
  GPIO-driven chip selects (BCM 26 = left half, BCM 16 = right half), not by
  the hardware CE line.
- **GPIO:**
  - reset: BCM 27
  - DC (command/data): BCM 22
  - busy: BCM 17, active-low, with pull-up
- **Init:** reset, then a fixed list of about 21 register writes, each sent to
  CS0, CS1 or both. The bytes are copied verbatim from the Pimoroni driver,
  with attribution.
- **Frame:** rotate the 1600 × 1200 index buffer to the panel's 1200 wide ×
  1600 tall orientation. Split it into two 600-column halves, packed at 4 bpp
  (two pixels per byte, high nibble first), about 480 KB per controller.
- **Refresh:** send DTM (0x10) to each half, then PON (0x04), wait for busy,
  DRF (0x12), wait up to 65 s for busy to clear, then POF (0x02).
- **EEPROM:** I²C address 0x50, 29-byte struct (`<HHBBB22p`). The display
  variant is byte 6.

Pimoroni's Python library is used once, in milestone 0, as a known-good
reference for the hardware. The Pi needs no Python at runtime. The plan
avoids the `rppal` crate (its long-term maintenance is uncertain) and uses
the kernel `spidev` and GPIO character-device interfaces directly.

## 4. Data and storage

```
/opt/gatefold/live/
  config.json          settings, account list (priority order), no secrets
  secrets.bin          AEAD-encrypted tokens/passwords (key in key.bin, 0600)
  photos/<id>/
    original.<ext>     kept for re-processing (needed to switch orientation)
    thumb.webp         ~320 px dithered preview for the UI
    frame-l.gfb        landscape frame, 4 bpp palette indices
    frame-p.gfb        portrait frame
    meta.json          name, upload date, crop focus per orientation, enabled,
                       panel profile the frames were made for
  art-cache/           album art and posters by key, LRU-capped (~200 MB)
```

An **account** record holds an id, provider, display label (such as
"Alex's Spotify"), enabled flag, provider settings and a pointer into
`secrets.bin`. **Priority** is simply the order of the accounts array.

## 5. Behaviour

### 5.1 Providers

Each enabled account runs a polling task behind a `Provider` trait, which is
documented for contributors. Each task produces:

```rust
enum Playback {
    Idle,
    Playing { item: MediaItem, progress: Option<Duration>, paused: bool,
              up_next: Option<MediaItem>, observed_at: Instant },
    Error   { kind: ErrorKind, retry_at: Instant },   // auth, network, rate limit
}

enum MediaKind { Track, PodcastEpisode, Movie, TvEpisode, Other }

struct MediaItem {
    kind: MediaKind,
    title: String,
    subtitle: Option<String>,   // artist / show / series
    context: Option<String>,    // album / "S2 · E5 · Title" / year
    duration: Option<Duration>,
    art: ArtRef,                // square cover or 2:3 poster (+ backdrop)
}
```

Service details are in [services.md](services.md). Spotify is supported
**directly only**. Last.fm and ListenBrainz come later, and only as bridges for
services that have no now-playing API.

### 5.1a Polling and latency

No service offers push updates, so Gatefold polls. Slow idle polling would make
the screen badly late: with a 30–60 s idle poll plus a ~30 s panel refresh, a
song could be a minute in before it appears, and a short track might never
appear. The idle poll therefore stays fast, and the timing logic in §5.3 hides
most of the panel's slowness.

| State | Spotify poll | Why |
|---|---|---|
| Playing | Every 5 s, plus a poll timed for 1 s after `duration − progress` | Catch skips, and confirm track changes immediately |
| Recently active (within 20 min of the last playback) | Every 5 s | People pause and resume, or pick the next album |
| Idle (awake hours) | Every 10 s (setting: 5–30 s) | Playback start appears on screen within ~10 s + refresh time |
| Quiet hours | Every 60 s, or off if now playing is suppressed overnight | Nothing will be drawn anyway |

Self-hosted servers (Navidrome, Jellyfin, Plex) have no quota, so they use the
same rates.

- **Budget:** a request is about 2 KB. 10 s idle polling is about 8,600
  requests a day per account. Spotify's Personal-tier quota is shared across a
  developer account's apps and is **unpublished**, so:
  - every account shows its request rate in the Services UI
  - `429` with `reason: QUOTA_EXCEEDED` stops polling until `Retry-After`
    (which can be long) and shows "Spotify quota reached" in the UI. A plain
    `429` backs off for `Retry-After` and retries 3–5 times
  - milestone 5 includes a multi-day soak test on a real account to find a safe
    idle rate before choosing the default
- `/me/player/queue` is fetched only on a track change, not every poll, because
  up next is drawn only then (and for the anticipation in §5.3).
- **Worst case from pressing play to the art on screen:** idle poll (≤10 s) +
  render (~2 s, cached art less) + panel (~20–35 s).

### 5.2 Arbiter (which account wins)

1. Walk the accounts in priority order. The first account that is **playing
   (not paused)** wins.
2. If none is playing, an account that **paused** within the grace period
   (default 3 min, and longer for video, default 10 min) keeps the screen.
3. Otherwise the screen goes to **Photos**.
4. **Stickiness:** a lower-priority account that is playing is never
   interrupted by a higher-priority account *pausing*. It is interrupted only
   when the higher one *starts playing*. This avoids flip-flopping.
5. Errors count as idle. They show in the UI, never on the panel.

### 5.3 Display worker (refresh policy)

- It holds a single "desired frame" slot. The arbiter and slideshow overwrite
  it, and the worker always renders the latest one when the panel is free.
  Ten skips in 30 s cost at most two refreshes.
- **Measured refresh time:** the worker records how long each refresh takes
  (`T_refresh`, moving average). It varies with temperature. The timing rules
  below use it.
- **Pre-render:** as soon as up next is known, render and dither its frame in
  the background and fetch its art. When the change comes, the refresh starts
  with no render delay.
- **Anticipation (default on):** while a track plays uninterrupted and up next
  is known, start refreshing the *next* track's frame `T_refresh` seconds before
  the current track ends. The panel then finishes as the next song begins,
  instead of 30 s into it. If the poll just after the change shows a different
  track (shuffle reshuffled, skip, stop), the worker corrects with one more
  refresh. That's the cost of a wrong guess. Anticipation is skipped for
  tracks with no up next (radio, last in queue) and redone after a seek.
- **Short tracks:** a track that would be on screen for less than about 15 s
  is not drawn. This applies whether its refresh would finish late (a change
  that wasn't anticipated, with less than `T_refresh + 15 s` left) or whether
  the track itself is shorter than that (interludes, skits). Gatefold anticipates
  the track after it instead, which needs the queue to have 2+ entries. If
  there's no up next, show the short track anyway so the screen doesn't keep
  stale content. Each skipped track is listed in the Now screen of the web UI,
  so it's clear why it never appeared.
- **Settle delay:** after a change that wasn't anticipated (a manual skip),
  wait about 3 s before refreshing. This catches skip-throughs cheaply.
- **Same-content check:** skip the refresh when the new frame hashes the same
  as the current one.
- **Album mode** (setting): show album art and album/artist only, so playing
  an album straight through doesn't refresh on every track. Default is off.
  Video has an equivalent: "series mode" shows the series poster only.
- **Up-next changes alone never trigger a refresh.** Up next is drawn only as
  part of a track-change refresh.
- **No progress bars.** Showing progress would mean refreshing during playback.
- **Quiet hours:** no refreshes overnight (default 23:00–07:00). The
  slideshow pauses, and optionally now playing too.
- On shutdown or long idle, leave the last image on screen (e-paper keeps it
  with no power).

### 5.4 Photo slideshow

- Settings:
  - interval: default 15 min, minimum 2 min
  - order: shuffle with no repeats until every photo has shown, or upload order
  - fit mode: **fill** crops to the screen's aspect ratio using a focus point;
    **fit** letterboxes on a chosen palette colour
- When playback ends, return to the photo that was interrupted.
- Optional small caption (photo name or date) in a corner.
- Stretch: on a landscape screen, pair two portrait photos side by side
  (and two landscape photos stacked on a portrait screen).

### 5.5 Orientation

- Landscape (1600 × 1200) and portrait (1200 × 1600) are supported from the
  first release. Orientation is a setting (0°, 90°, 180° or 270°), so the frame
  can hang either way up and with the cable on any side.
- Every photo gets both frames at upload time, each with its own crop focus.
  Changing orientation is instant. A profile change re-processes from originals
  in the background.
- Every now-playing layout has a landscape and a portrait version.

### 5.6 Now-playing layouts

Music, landscape (classic):

```
┌──────────────────────────────────────────────────────────┐
│ ┌──────────────────────────┐                             │
│ │                          │   TITLE OF THE TRACK        │
│ │                          │   Artist Name               │
│ │       album art          │   Album · 1997              │
│ │       1100 × 1100        │                             │
│ │                          │                             │
│ │                          │   Up next                   │
│ │                          │   Next Title — Next Artist  │
│ └──────────────────────────┘   ● Spotify · Alex          │
└──────────────────────────────────────────────────────────┘
```

Video, landscape (poster is 2:3):

```
┌──────────────────────────────────────────────────────────┐
│ ┌────────────────┐                                       │
│ │                │   SERIES NAME                         │
│ │                │   S2 · E5  Episode Title              │
│ │    poster      │   2019 · 48 min                       │
│ │    ~780×1170   │                                       │
│ │                │   Up next                             │
│ │                │   S2 · E6  Next Episode               │
│ └────────────────┘   ● Jellyfin · Living room            │
└──────────────────────────────────────────────────────────┘
```

- **Music, portrait:** square art full width at the top, with text below.
- **Video, portrait:** the 2:3 poster fills most of the 3:4 screen, with a
  text band beneath. This is the most natural fit.
- **Full-bleed (optional):** music art fills the height, or for video the
  landscape backdrop fills the screen, with text on a solid band.
- **Background:** white, or a palette colour derived from the art.
- **Text:** large, high-contrast black on white. Coloured text looks poor at
  small sizes on colour e-paper, so colour is kept for accents.

### 5.7 Physical buttons (stretch)

A: next photo. B: switch to photos now (snooze now playing for 30 min).
C: force a refresh. D: hold for 5 s to show the IP/QR code for the web UI.
Pins come from the panel profile.

## 6. Image pipeline

1. **Decode** at reduced scale (JPEG DCT scaling or `zune-jpeg`) straight to
   about 2× the target size. Never decode a 48 MP image at full size on the Pi.
   - **HEIC/HEIF:** supported through system `libheif` (via `libheif-rs`).
     libheif can't decode at reduced scale, so a 12 MP HEIC uses about 36 MB
     while decoding, which is fine. A 48 MP one uses about 150 MB, so large
     HEICs are decoded alone in the queue, with a pixel cap and a clear error
     above it. Many iPhone browser uploads already arrive as JPEG, because
     iOS converts them when picking a file. Desktop exports usually stay HEIC.
   - Also accepted: JPEG, PNG and WebP.
2. **Apply EXIF orientation**, then crop (fill) or fit for each screen
   orientation.
3. **Tone:** mild saturation and contrast boost, tuned per panel profile, with
   optional per-photo adjustments later.
4. **Dither** to the measured panel palette in a perceptual space (OKLab),
   using Floyd–Steinberg as the baseline and comparing Atkinson and blue-noise
   ordered dithering for photos. Pimoroni blends saturated and desaturated
   palettes at 0.5 saturation. That's a reasonable starting point before
   measuring.
5. **Store** packed 4 bpp frames (960 KB each) plus a WebP preview of the
   *dithered* result, so the UI shows what the panel will look like.

Album art and posters follow the same path at render time (cache the dithered
art by key so repeat plays are instant).

## 7. Web UI

Four screens, in the Paperphase visual family (warm paper) with its own accent:

1. **Now:** a live preview of the panel as rendered (the dithered image),
   which account is active, what's queued for the next refresh, and recently
   skipped short tracks.
2. **Photos:** drag-and-drop or multi-file upload with per-file progress and
   queue position, a grid of dithered thumbnails, enable/disable, delete, and a
   focus point per orientation.
3. **Services:** the account list as a **draggable priority list** (with
   up/down buttons for keyboard use). Each row shows:
   - status: playing, idle, needs re-login or error
   - request rate
   - an on/off toggle and a menu

   **Add account** opens a picker: Spotify, Navidrome/Subsonic, Jellyfin,
   Plex, and later Last.fm, ListenBrainz, TIDAL, YouTube Music, Amazon Music
   and Deezer. Choosing a bridged service opens its guided Last.fm or
   ListenBrainz flow.
4. **Settings:**
   - display: orientation, slideshow, now-playing layouts
   - playback: album/series mode, grace periods
   - schedule: quiet hours, time zone
   - device: name and password
   - advanced: panel profile override, poll rates

**Access:** LAN only. Set a UI password on first run, because the UI holds
account tokens.

**API:** every UI action goes through a documented JSON API (token auth), so
makers can script Gatefold. For example: push a photo from Home Assistant,
snooze now playing, or read the current state.

## 8. Security

- Tokens and passwords are encrypted at rest (AEAD, local key, 0600), as in
  Paperphase. Prefer tokens or API keys over stored passwords wherever the
  service allows.
- Secrets never go to the browser after saving. Masked fields; never logged.
- PKCE for Spotify: no client secret on the Pi.
- API tokens are separate from the UI password, can be revoked, and are listed
  in Settings.

## 9. Delivery milestones

| # | Milestone | Done when |
|---|---|---|
| 0 | **Panel spike** | EEPROM display ID (21 or 27) and button pins recorded here. A test image is shown using Pimoroni's Python library as the reference. Refresh time measured. Panel colours photographed and measured for the palette profile |
| 1 | **Skeleton + Rust driver + simulator** | Rust workspace, `gatefold-panel` EL133UF1 driver showing the same test image as milestone 0, EEPROM detection, simulator writes PNGs, display worker with coalescing, systemd unit |
| 2 | **Photos** | Upload (JPEG, PNG, WebP, HEIC), queued processing, both orientations, dithering compared on the real panel, slideshow, Photos UI |
| 3 | **Navidrome** | Subsonic provider end to end (no OAuth, so it's the easiest first provider), music layouts in both orientations |
| 4 | **Arbiter + Services UI** | Several accounts, drag priority, grace and stickiness rules, status display |
| 5 | **Spotify (direct)** | Guided Client ID setup, PKCE with paste-back code, queue for up next, pre-render and anticipation, short-track rules. Multi-day soak test on a real account to set the default idle poll rate |
| 6 | **Jellyfin + Plex** | Both providers, video layouts (poster, series/episode), series mode, Plex PIN linking |
| 7 | **Bridges (non-Spotify services)** | Last.fm and ListenBrainz, guided flows for TIDAL, YouTube Music, Amazon Music and Deezer, cover-art fallback chain |
| 8 | **Polish + release** | Quiet hours, buttons, album mode, first-run password, JSON API docs, install script, signed release packaging, docs site |

## 10. Decisions

- **2026-12-18: Spotify is direct only.** Last.fm and ListenBrainz are used only
  as bridges for services with no now-playing API.
- **2026-12-18: each owner creates their own Spotify app (Personal tier).**
  Odd Orbit is a personal project, not a registered business, so the Business
  tier (KYB verification) isn't an option. Limits that follow from this: up to 6
  Spotify users per app (owner + 5), the app owner needs Premium, and quota is
  shared across the owner's developer account. The connect flow must make
  creating the app painless.
- **2026-12-18: Spotify login uses a pasted code (loopback redirect).** No
  relay at first. The owner registers `http://127.0.0.1:43117/callback`,
  approves access, then copies the address the browser ends up on into
  Gatefold. Gatefold takes the code from it and exchanges it with its PKCE
  verifier. A relay can be added later if this proves too awkward.
- **2026-12-18: Jellyfin and Plex are in scope, including video.** Movies and
  TV show the poster for the playing item.
- **2026-12-18: landscape and portrait from the first release.**
- **2026-12-18: HEIC uploads are supported** through system libheif.
- **2026-12-18: native Rust panel driver.** Pimoroni's Python library is used
  only as a reference in milestone 0.
- **2026-12-18: public release for makers, tinkerers and developers.**
- **2026-12-18: the owner's panel is a pre-Nov-2025 13.3" (side buttons),
  assumed Spectra 6.** It is still to be confirmed from the EEPROM in
  milestone 0.
- **2026-12-18: PolyForm Noncommercial 1.0.0**, the same as Paperphase
  (`LICENCE.md`). The driver port keeps Pimoroni's MIT notice.
- **2026-12-18: repository is `Odd-Orbit-Software/Gatefold` on GitHub.**

## 11. Open questions for the owner

None at the moment.

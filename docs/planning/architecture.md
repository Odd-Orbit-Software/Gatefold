# Gatefold architecture

We wrote this draft on 2026-12-19. [plan.md](plan.md) gives the product scope
and the decisions. This document tells how the software parts work together.

## 1. Principles

- **One process, one binary.** `gatefold serve` runs all parts. There is no
  database, message broker, Python or web server in front of it.
- **Decisions are pure functions of state and time.** A state machine decides
  which account receives the screen, when to do a refresh and what to
  anticipate. The state machine receives `now` as an input. Tests can run hours
  of scripted playback in milliseconds, with a fake clock.
- **Slow and blocking work stays off the async runtime.** These tasks run on
  dedicated threads:
  - the panel (SPI, and waits of 8–26 s for the busy line)
  - dithering
  - photo decode

  Tokio does only network work and timers.
- **Memory has limits.** Gatefold decodes one photo at a time. One frame at a
  time waits for the panel. Each cache has a size limit. The target is less
  than 120 MB resident in normal use. The Pi has 415 MB available.
- **Contributors add a feature in one location.**
  - A new music service is one `Provider` implementation, with its login flow.
    It needs no UI code.
  - A new panel is one `Panel` implementation and one profile.

## 2. Components

```
                ┌──────────────────────── gatefold serve ─────────────────────────┐
 browser ──────▶│ HTTP (axum)                                                     │
  UI, API, SSE  │  /  embedded UI    /api/v1/*  JSON    /api/v1/events  SSE       │
                │      │ commands                         ▲ state, previews       │
                │      ▼                                  │                       │
                │ ┌──────────┐  config   ┌──────────────────────────┐             │
                │ │  Store   │◀─────────▶│   Account supervisor     │             │
                │ │ config,  │           │ one task for each account│──▶ Spotify, │
                │ │ secrets, │           │ (Provider impls)         │    Navidrome│
                │ │ photos   │           └────────────┬─────────────┘    Jellyfin,│
                │ └────┬─────┘     AccountState (watch)│                  Plex …   │
                │      │                              ▼                           │
                │      │    ┌──────────────────────────────────────────┐          │
                │      │    │ Director (pure state machine + timers)   │◀─ buttons│
                │      │    │ account selection · slideshow · timing   │          │
                │      │    └───────────────┬───────────┬──────────────┘          │
                │      │      RenderJob     │           │ ShowRequest             │
                │      ▼                    ▼           ▼                         │
                │ ┌──────────────┐  ┌──────────────┐  ┌──────────────────────┐    │
                │ │ Photo worker │  │ Render worker│─▶│ Panel worker         │──▶ panel
                │ │ (thread)     │  │ (thread)     │  │ (thread, owns Panel) │    │
                │ └──────────────┘  └──────┬───────┘  └──────────┬───────────┘    │
                │                          │ art                 │ RefreshReport  │
                │                   ┌──────▼──────┐              └──▶ Director    │
                │                   │ Art cache   │◀─ HTTP (posters, covers)      │
                │                   └─────────────┘                               │
                └─────────────────────────────────────────────────────────────────┘
```

| Component | Runs on | Owns | Connects to |
|---|---|---|---|
| HTTP server | tokio | sessions, API tokens | Store (commands), Director (actions), SSE clients |
| Store | the caller's thread, atomic file writes | `config.json`, `secrets.bin`, photo metadata | all components (read), HTTP server (write) |
| Account supervisor | tokio, one task for each account | provider instances, poll timers | sends `AccountState` on one `watch` channel for each account |
| Director | tokio task (the logic is pure and synchronous) | the current decision, slideshow position, timing state | receives account states, settings, buttons, clock and refresh reports. Sends render jobs and show requests |
| Render worker | dedicated thread | the frame cache (current frame, next frame) | art cache, `gatefold-render` |
| Art cache | tokio (fetch) + blocking pool (decode) | `art-cache/` on disk, LRU | provider art URLs, MusicBrainz and iTunes as second sources |
| Photo worker | dedicated thread, queue with a size limit | photo processing | Store |
| Panel worker | dedicated thread | the `Panel` | one frame slot in, `RefreshReport` out |
| Buttons | dedicated thread (GPIO edge events) | button lines | sends `ButtonPressed` to the Director |

## 3. Data flow: a track change

1. A **Spotify task** polls `currently-playing` and sees a new track. The task
   sends `AccountState::Playing { item, progress, paused: false, … }`. The
   track changed, so the task also fetches the queue.
2. The `watch` change starts the **Director**. The account selection finds the
   account that receives the screen (priority, grace, stickiness). Then the
   timing rules select one of these actions:
   - Show the track now, after the settle delay.
   - Do nothing. The Director anticipated the track, so the track is on the
     screen or its refresh is in progress.
   - Do not show the track, because it is too short. Anticipate the track
     after it.
3. The Director sends a **RenderJob** (`Scene::NowPlaying { current, prev,
   next, layout }`) to the render worker. It also sends a pre-render job for
   the scene after this scene, so that the next frame is ready early.
4. The **render worker** does these steps:
   1. It fetches the art from the cache, or from the network.
   2. It makes the layout of the scene.
   3. It dithers the images.
   4. It draws the text into the palette buffer.
   5. It stores an `IndexedFrame` with a content hash.
5. The Director sends a **ShowRequest { frame_id, speed, not_before }**. The
   Director reads `speed` from the settings for the scene type (now playing or
   photos). The frame
   slot of the panel worker keeps only the newest request. A new request
   replaces an older request that did not start.
6. The **panel worker** controls the panel for approximately 8–26 s, by
   speed. Then it sends `RefreshReport { frame_hash, speed, started, finished }`.
   - The Director updates `T_refresh` and the record of the frame on the
     screen.
   - SSE sends the new preview to each open browser.

Photos use the same path with `Scene::Photo { id }`. The frame is already on
the disk, so the render step only reads the frame.

## 4. Crates

```
crates/
  gatefold/            binary: CLI, wiring, HTTP server, workers, embedded UI
  gatefold-core/       types, Director state machine, config + store, Clock
  gatefold-render/     layouts, text, scaling, palette, dithering (no I/O)
  gatefold-panel/      Panel trait, EL133UF1 driver, EEPROM detection, simulator, profiles
  gatefold-providers/  Provider + LinkFlow traits, Spotify, Subsonic, Jellyfin, Plex, Last.fm, ListenBrainz
web/                   TypeScript UI (esbuild, no framework). web/dist is committed and embedded into crates/gatefold at compile time
```

The dependencies go in one direction only:

- `gatefold` uses all other crates.
- `gatefold-providers` uses `gatefold-core`.
- `gatefold-render` uses `gatefold-core` (for the types) and `gatefold-panel`
  (for `IndexedFrame` and the palette of the profile).
- `gatefold-panel` uses no other Gatefold crate. It contains `IndexedFrame`,
  `PanelProfile` and `RefreshSpeed`, because these types describe the
  hardware.

`gatefold-render` and `gatefold-core` can compile to WebAssembly if the UI
needs an exact preview in the browser. The first release does not do this,
because the server sends the preview images.

## 5. Interfaces

### Provider

```rust
pub trait Provider: Send {
    /// Read the current playback. The provider sets its own poll schedule.
    async fn poll(&mut self, cx: &PollCx) -> Result<Observation, ProviderError>;

    /// Up next. The supervisor calls this only when the current item changes.
    async fn up_next(&mut self, cx: &PollCx) -> Result<Vec<MediaItem>, ProviderError>;

    /// The time to the next poll, from the last result (playing, idle, track end).
    fn next_poll(&self, last: &Observation, policy: &PollPolicy) -> Duration;
}

pub enum ProviderError {
    Auth,                          // login necessary: the UI shows it, polling stops
    RateLimited { retry_after: Duration, quota: bool },
    Network(String),               // wait, then try again
    Unexpected(String),
}
```

The supervisor owns these tasks: retries, backoff, request counts and the
schedule for token refresh. Each provider only changes API responses into
Gatefold types.

### Login flows (no UI code for each provider)

Each provider describes its login as a list of steps. The UI shows each step
type in one standard way:

```rust
pub enum LinkStep {
    Form { fields: Vec<Field> },                       // Navidrome, Jellyfin: URL, user, password
    Instructions { markdown: String, next: Box<LinkStep> }, // "make a Spotify app", with copy buttons
    OpenThenPaste { url: Url, paste_label: String },   // Spotify PKCE paste-back
    ShowCode { code: String, url: Url, poll_every: Duration }, // Plex PIN at plex.tv/link
    Choose { options: Vec<Choice> },                   // select a Plex server or user
    Done { label: String },
}
```

The provider keeps the state of the flow (PKCE verifier, PIN id) on the
server. Secrets go into the encrypted section of the Store. Gatefold never
sends them back to the browser.

### Panel

```rust
pub trait Panel: Send {
    fn profile(&self) -> &PanelProfile;           // size, palette, button pins
    fn show(&mut self, frame: &IndexedFrame, speed: RefreshSpeed) -> Result<RefreshStats, PanelError>;
}
```

There are two implementations:

- `El133uf1` uses spidev and gpiocdev.
- `Simulator` writes a PNG file with the measured palette of the profile, so
  the PNG looks like the real panel.

Gatefold selects the `PanelProfile` from the EEPROM `display_variant` field, or
from the `--panel` option.

### Director

```rust
pub struct Director { /* decision, slideshow cursor, timing state */ }

impl Director {
    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Effect>;
    pub fn next_wakeup(&self) -> Option<Instant>;
}

pub enum Event  { Account(AccountId, AccountState), Settings(Settings),
                  Refreshed(RefreshReport), Button(Button), Tick, Snooze(Duration) }
pub enum Effect { Render(RenderJob), Show(ShowRequest), Prerender(RenderJob),
                  Publish(UiState) }
```

The async wrapper has approximately 30 lines. It does these steps in a loop:

1. Wait for a channel message, or for the time from `next_wakeup()`.
2. Call `handle`.
3. Do the effects.

All rules from plan.md §5.2–5.3 are in `handle`: grace, stickiness,
anticipation, short tracks, settle delay and quiet hours. The tests are a
table of `(events, times) → effects`.

## 6. Storage

```
/var/lib/gatefold/            (systemd StateDirectory, owner: the gatefold user)
  config.json                 settings + accounts in priority order, no secrets
  secrets.bin                 XChaCha20-Poly1305, key in key.bin (0600)
  photos/<id>/                original, meta.json, frame-l.gfb, frame-p.gfb, thumb-l.png, thumb-p.png
  art-cache/                  fetched art + dithered art, LRU ~200 MB
  frames/current.gfb          last frame on the screen (after a restart, no refresh is necessary)
```

- All writes are atomic: write to a temporary file, fsync, then rename. This is
  the same method as `atomic_file.rs` in Paperphase. After a power failure, the
  config is never half written.
- The `.gfb` frame file has a small header (magic `GFB1`, width, height,
  palette hash, profile id). The 4 bpp indices follow the header
  (`gatefold-panel/src/gfb.rs`).
- The thumbnails are PNG, not WebP, because the `image` crate writes WebP
  only without loss. We did not compare the file sizes. If the
  profile in the header is not the current profile, Gatefold processes the
  photo again from its original.

## 7. HTTP API (v1)

| Method & path | Purpose |
|---|---|
| `GET /api/v1/state` | Mode, active account, now playing, frame on the screen, next frame, short tracks that Gatefold did not show |
| `GET /api/v1/events` | Server-sent events: state changes, refresh progress, previews |
| `GET /api/v1/preview/current.png` | Dithered image of the frame on the panel |
| `GET/POST/DELETE /api/v1/photos[/{id}]` | List, upload (streamed to the disk, with a size limit), delete |
| `PATCH /api/v1/photos/{id}` | Enable, caption, crop focus for each orientation |
| `GET /api/v1/accounts` · `PUT /api/v1/accounts/order` | List with status, set the priority order |
| `POST /api/v1/accounts/link/{provider}` · `POST …/link/{flow}/step` | Run a login flow |
| `PATCH/DELETE /api/v1/accounts/{id}` | Rename, enable or disable, unlink |
| `GET/PATCH /api/v1/settings` | All settings |
| `POST /api/v1/actions/{next-photo,snooze,refresh}` | The same actions as the buttons |
| `POST/DELETE /api/v1/tokens` | API tokens for scripts |

The browser UI uses a session cookie (password login). Scripts use
`Authorization: Bearer` tokens. The two methods use the same handlers.

## 8. Memory budget (Pi Zero 2 W, 415 MB available)

| Item | Size |
|---|---|
| Binary, tokio (2 worker threads), TLS, HTTP | ~15–20 MB |
| Current frame + one pre-rendered frame (1 byte for each pixel during work) | ~4 MB |
| Render work area: RGB8 canvas 1600×1200 + two error-diffusion rows | ~6 MB |
| Art during decode (≤1200 px) | ~5 MB |
| Photo decode, JPEG scaled to ≤2× target | ≤ ~25 MB |
| HEIC decode in `heif-dec`, a separate process (libheif cannot decode at a smaller scale) | Measured on the Pi: 100 MB peak and 12 s for a 12 MP photo. Approximately 300 MB at 48 MP. One at a time. Then Gatefold decodes the JPEG that `heif-dec` wrote, with the same limits as an upload |
| **Normal use** | **~40–60 MB**. Peak during a large HEIC upload: ~200 MB |

## 9. Build, deploy, update

- **Build:**
  - The target is `aarch64-unknown-linux-gnu`.
  - GitHub arm64 runners build the releases natively. Then we do not need to
    cross-compile libheif.
  - For local development, use `cargo zigbuild` or `cross` with an arm64
    sysroot.
  - A build on the Zero 2 W itself is possible, but slow.
- **Package:** a tarball or `.deb` with the binary, a systemd unit and an
  install script. The script does these steps:
  1. It makes the `gatefold` user and adds it to `spi`, `i2c` and `gpio`.
  2. It turns on SPI and I²C, and adds `spi0-0cs`.
  3. It asks the owner to restart the Pi.
- **systemd:** `StateDirectory=gatefold`, with the same hardening as
  Paperphase (`ProtectSystem=strict`, `NoNewPrivileges`, `UMask=0077`). Add
  `DeviceAllow` for `/dev/spidev0.0`, `/dev/gpiochip0` and `/dev/i2c-1`.
- **Updates in the first release:** download the release and run the install
  script again. A signed self-update, as in Paperphase, can come later.

## 10. Tests

| Layer | Method |
|---|---|
| Director | Table tests with a fake clock: fast skips, short tracks, correct and wrong anticipation, pause and grace, priority changes, quiet hours |
| Providers | We record responses from the real APIs. A local mock server sends them again, with synthetic accounts. The tests cover token refresh, `429` and quota errors, and bad response bodies |
| Render | Golden-image tests: each layout × orientation × sample art makes a PNG. The test compares the PNG with a reference file in the repository |
| Panel driver | A mock SPI/GPIO records each command and each byte. We record the same sequence from the Pimoroni Python driver on the real Pi (with patches to `spidev` and `gpiod` that log each call). The Rust driver must send the same bytes before it controls the panel |
| End to end (desktop) | `gatefold serve --panel simulator --provider mock`, with the UI in a browser and Playwright tests, as in Paperphase |
| Hardware | On the Pi: refresh time, RSS during a test of several days, button events, a real Spotify account. We report these results separately from the desktop results |

# Gatefold plan

We wrote the first draft on 2026-12-18. The agreed decisions are in §10. The
open questions are in §11.

## 1. What Gatefold is

Gatefold is a photo frame that changes into a record sleeve or a film poster.
It has two modes:

- **Photos (idle):** Gatefold shows the photos that the owner uploads from the
  web UI, one after another.
- **Now playing:** when a linked account plays an item, Gatefold shows the
  item:
  - **Music:** the album art, artist, title and album. When the service gives
    the next item, Gatefold also shows "up next".
  - **Video (Jellyfin, Plex):** the poster and the title. For TV, Gatefold also
    shows the series, season and episode, and up next when available.

The owner can link many accounts, also from the same service (for example two
Spotify users or two Navidrome servers). The owner drags the accounts into
priority order. The account with the highest priority that plays an item receives
the screen.

**Audience:** Gatefold is a public Odd Orbit release for makers, tinkerers and
developers. It is not for the general public. This has these results:

- **Documentation:** clear documents, and a simulator that runs on a desktop
  computer.
- **Automation and contributions:**
  - a documented JSON API
  - a provider interface that contributors can implement
  - panel profiles, so that contributors can add other Inky sizes
- **UI:** the UI can expect some technical knowledge. For example, the owner
  must make a Spotify app.

Gatefold does much less than Paperphase. It has no layout editor, plugins,
pages or components.

## 2. Hardware and its limits

The owner's board is a **2025-edition 13.3" Inky Impression with side
buttons**. Pimoroni moved the buttons to the rear in November 2025, so the
owner's board is from before that change.

We read its EEPROM on 2026-12-18. The values:

- width 1600, height 1200, colour 6, PCB variant 100
- **`display_variant` 21: "Spectra 6 13.3 1600 x 1200 (EL133UF1)"**
- written on 2025-08-15

The Pimoroni tables also list ID 27 for the same panel ("AC"). The Gatefold
13.3" profile accepts the two IDs.

| | |
|---|---|
| Panel | Inky Impression 13.3", E Ink Spectra 6, EL133UF1 controller (two controllers, one for each half) |
| Resolution | 1600 × 1200 (4:3). Landscape and portrait |
| Colours | 6: black, white, yellow, red, blue, green (driver codes 0, 1, 2, 3, 5, 6) |
| Refresh | Three speeds (PLL register 0x30). Measured on 2026-12-19 on the owner's Pi (table below). Gatefold does not use partial refresh |
| Board | Raspberry Pi Zero 2 W, 512 MB RAM (415 MB available) |
| Buttons | 4, active-low, with pull-ups. Measured on 2026-12-19: **A = BCM 5, B = BCM 6, C = BCM 25, D = BCM 24**. The older Inky map (5, 6, 16, 24) does not apply, because BCM 16 is the second chip select of the 13.3" |

### Refresh speeds

The init sequence sets the refresh speed in the PLL register (0x30). The
driver does the init before each refresh, so Gatefold can select a speed for
each refresh with no extra cost.

The panel refresh time depends on the idle time before the refresh:

- **Cold:** the panel was idle for 40 s or more.
- **Warm:** the previous refresh finished 20 s or less before.

| Speed | PLL value | Cold refresh | Warm refresh |
|---|---|---|---|
| NORMAL (Pimoroni default) | 0x08 | 26.13 s | 18.72 s |
| MEDIUM | 0x04 | 22.82 s | 12.51 s |
| FAST | 0x07 | 14.31 s | 7.61 s |

- We measured these values on 2026-12-19 with the Gatefold driver. The
  Pimoroni Python driver gave the same times. We did not measure the room
  temperature.
- At FAST, the refresh was warm after 20 s of idle time and cold after 40 s,
  60 s and 180 s. The limit is between 20 s and 40 s. The profile uses 20 s,
  because this value is safe.
- The extra cold time is different for each speed (+6.7 s, +10.3 s, +7.4 s).
  Thus the cold refresh is not a constant delay before the start. The panel
  possibly runs a longer sequence when it is cold.
- The two drivers power off (POF) and reset the panel after each refresh. Thus
  the cause is in the panel or its controller, not in the driver state. We do
  not know the cause.
- Now-playing refreshes are usually minutes apart, so they are usually cold.
  In normal use, a now-playing refresh at FAST takes approximately 14 s.
- The Pimoroni value of "~12 s" agrees with a warm refresh at MEDIUM.
- The Pimoroni driver says: "faster speeds reduce colour saturation, especially
  blue and green". We must compare the quality of the three speeds on the
  panel, in daylight, with photos and album art.
- 2026-12-19: the owner watched the panel during the speed tests, in warm
  room light. The test image had six solid colour bands, with no dithering.
  The owner saw only a small difference between FAST and NORMAL.
- The SPI transfer takes 0.9–1.3 s with the Pimoroni driver and 0.78 s with
  the Gatefold driver. Setup takes 0.33 s. The panel refresh is the largest
  part of the time.

### Panel profile

A **panel profile** contains these values:

- `width` and `height`
- `palette`: the measured colours and the driver codes
- the refresh speeds, with a warm time and a cold time for each speed, and
  the warm window
- `driver`
- the button pins

At start-up, Gatefold selects the profile from the EEPROM field
`display_variant`. The owner can select a different profile in the settings. The renderer, the ditherer, the
frame format and the refresh rules read all their values from the profile.

The first release includes only the 13.3" profile. Each other Inky panel
(7.3" Spectra 6, older 7-colour boards) needs its own controller driver.
Contributors can add these panels.

### Results of these limits

- **Each change costs a full refresh of approximately 8–26 s,** by speed and
  idle time (§2, "Refresh speeds"). The screen shows
  a series of states. It is not a live screen. When the owner skips tracks
  quickly, Gatefold must combine the skips into one refresh of the latest
  state (§5.3).
- **Image quality depends on the dithering.** Six colours need good error
  diffusion against the *measured* colours of the panel, not the nominal RGB
  values. This has the largest effect on quality, so it has its own milestone.
- **There is little RAM.** Phone photos have 12–48 MP. Gatefold processes each
  photo one time, at upload. It makes frames that are ready for the panel, so
  the slideshow only reads a stored buffer. Gatefold processes one photo at a
  time, in a queue.

## 3. Architecture

Gatefold uses the same stack as Paperphase, so we can use the same knowledge
and tools:

- one Rust binary (axum + tokio)
- a small TypeScript web UI, embedded in the binary
- a systemd unit on Raspberry Pi OS Lite

[architecture.md](architecture.md) gives the full design: components, data
flow, interfaces, storage, API, memory budget, build and tests.

### Crates

- `gatefold`: the binary, the HTTP server, the workers and the embedded UI.
- `gatefold-core`: shared types, the Director (the state machine that selects
  the account and controls the timing), settings and storage.
- `gatefold-providers`: the `Provider` and login-flow traits, and all music and
  video services.
- `gatefold-render`: layout, text (fontdue), scaling, palette and dithering.
  This crate does no I/O, so we can test it on a desktop computer.
- `gatefold-panel`: panel profiles, EEPROM detection and controller drivers
  (`spidev` + `gpiocdev`, I²C for the EEPROM). It is a separate crate, so we
  can test the driver alone and use it again in other projects.

### Panel driver: native Rust

We will port the Pimoroni driver `inky_el133uf1.py` (MIT) to Rust. We estimate
300–400 lines of Rust and 1–2 days. Most of this time is tests on the hardware.
Gatefold does all the image work itself, so the port contains only the
hardware sequence:

- **SPI:** `/dev/spidev0.0` at 10 MHz. Two GPIO chip selects select the two
  controllers: BCM 26 for the left half and BCM 16 for the right half. The
  driver does not use the hardware CE line.
- **GPIO:**
  - reset: BCM 27
  - DC (command/data): BCM 22
  - busy: BCM 17, active-low, with pull-up
- **Init:** a reset, then a constant list of approximately 21 register writes. The
  driver sends each write to CS0, CS1 or the two. We copy the bytes exactly
  from the Pimoroni driver, with attribution.
- **Frame:**
  1. Turn the 1600 × 1200 index buffer to the panel orientation (1200 wide ×
     1600 tall).
  2. Divide it into two halves of 600 columns.
  3. Pack each half at 4 bpp (two pixels in each byte, high nibble first). Each
     controller receives approximately 480 KB.
- **Refresh:**
  1. Send DTM (0x10) to each half.
  2. Send PON (0x04) and wait for busy.
  3. Send DRF (0x12) and wait for busy to clear. Wait 65 s at most.
  4. Send POF (0x02).
- **EEPROM:** I²C address 0x50, a 29-byte struct (`<HHBBB22p`). Byte 6 is the
  `display_variant` field.

We use the Pimoroni Python library one time, in milestone 0, as a known-good
reference for the hardware. The Pi does not need Python at run time.

The plan does not use the `rppal` crate, because its long-term maintenance is
not certain. The driver uses the kernel `spidev` and GPIO character-device
interfaces directly.

## 4. Data and storage

```
/var/lib/gatefold/
  config.json          settings, account list (priority order), no secrets
  secrets.bin          AEAD-encrypted tokens/passwords (key in key.bin, 0600)
  photos/<id>/
    original.<ext>     kept to process the photo again (for example after a profile change)
    thumb.webp         ~320 px dithered preview for the UI
    frame-l.gfb        landscape frame, 4 bpp palette indices
    frame-p.gfb        portrait frame
    meta.json          name, upload date, crop focus per orientation, enabled,
                       panel profile of the frames
  art-cache/           album art and posters by key, LRU limit (~200 MB)
```

An **account** record contains:

- an id and a provider
- a label for the UI (for example "Alex's Spotify")
- an "enabled" flag
- the provider settings
- a pointer into `secrets.bin`

The **priority** is the order of the accounts array.

## 5. Behaviour

### 5.1 Providers

Each enabled account runs a polling task through a `Provider` trait. We
document this trait for contributors. Each task gives this result:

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

[services.md](services.md) gives the details of each service. Gatefold connects
to Spotify **only directly**. Last.fm and ListenBrainz are planned (milestone
7), as bridges for services that have no now-playing API.

### 5.1a Polling and latency

No service sends push updates, so Gatefold polls. Slow polling when idle makes
the screen very late. Example: with a 30–60 s idle poll and a ~28 s refresh, a
song can play for one minute before it appears. A short track can be over
before it appears. For this reason, the idle poll stays fast. The timing rules
in §5.3 hide most of the panel delay.

| State | Spotify poll | Reason |
|---|---|---|
| Playing | Every 5 s, and one poll 1 s after `duration − progress` | Find skips, and see each track change immediately |
| Recently active (20 min or less after the last playback) | Every 5 s | People pause and continue, or select the next album |
| Idle (during the day) | Every 10 s (setting: 5–30 s) | The art appears ~10 s + refresh time after the owner starts playback |
| Quiet hours | Every 60 s. No polling when the settings stop now playing at night | Gatefold does not change the screen at night |

Self-hosted servers (Navidrome, Jellyfin, Plex) have no quota, so Gatefold uses
the same rates for them.

- **Budget:** a request is approximately 2 KB. At 10 s, idle polling makes
  approximately 8,600 requests each day for each account. All apps of a Spotify
  developer account share one Personal-tier quota. Spotify does not publish the
  quota. For this reason:
  - The Services screen shows the request rate of each account.
  - A `429` with `reason: QUOTA_EXCEEDED` stops polling until `Retry-After`.
    This time can be long. The UI shows "Spotify quota reached".
  - A plain `429` waits for `Retry-After`, then tries again 3–5 times.
  - Milestone 5 includes a test of several days on a real account. This test
    finds a safe idle rate before we set the default.
- Gatefold fetches `/me/player/queue` only when the track changes, not at each
  poll. Gatefold shows up next only after a track change, and it uses the queue
  for anticipation (§5.3).
- **Longest delay from "play" to the art on the screen:** the sum of these
  times:
  - idle poll: 10 s or less
  - render: ~2 s, less with cached art
  - panel (cold): ~14 s at FAST, ~23 s at MEDIUM, ~26 s at NORMAL

### 5.2 Account selection (which account receives the screen)

1. Examine the accounts in priority order. The first account that **plays (not
   paused)** receives the screen.
2. If no account plays, an account that **paused** during the grace period
   keeps the screen. The grace period is 3 min for music and 10 min for video
   (defaults).
3. In all other conditions, the screen shows **Photos**.
4. **Stickiness:** when an account with a higher priority *pauses*, an account
   with a lower priority that plays keeps the screen. It loses the screen only
   when the account with the higher priority *starts to play*. This rule stops
   fast changes between accounts.
5. An account with an error counts as idle. The UI shows the error. The panel
   never shows it.

### 5.3 Panel worker (refresh rules)

- The panel worker has one slot for the frame to show next. The Director
  writes a new frame into this slot and replaces the old frame. When the panel
  is free, the worker shows the latest frame. Ten skips in 30 s cause two
  refreshes at most.
- **Speed for each refresh:** each scene type has its own speed setting in
  the Settings screen. The owner can select NORMAL, MEDIUM or FAST for each
  scene type. The defaults:
  - Now playing (music and video): FAST. A short delay is important here.
    During the speed tests, the owner saw only a small difference between
    FAST and NORMAL.
  - Photos: NORMAL. The delay is not important, and colour quality is
    important.
- **Measured refresh time:** the worker records the time of each refresh, for
  each speed and for cold and warm refreshes (`T_refresh`, moving average).
  The profile gives the start values. The timing rules below use the value for
  the selected speed. They use the warm value only when the previous refresh
  finished within the warm window of the profile (20 s).
- **Pre-render:** when Gatefold knows up next, it renders and dithers its frame
  in the background and fetches its art. When the track changes, the refresh
  starts immediately, with no render delay.
- **Anticipation (on by default):** Gatefold starts the refresh of the *next*
  track `T_refresh` seconds before the current track ends. This rule applies
  when the track plays without interruption and Gatefold knows up next.
  - The panel completes the refresh when the next song starts, not 8–26 s
    after it starts.
  - The first poll after the change can show a different track (new shuffle
    order, skip, stop). In that case, the worker corrects the screen with one
    more refresh. This is the cost of a wrong prediction.
  - Gatefold does not use anticipation for tracks with no up next (radio, last
    track in the queue). After a seek, Gatefold calculates the time again.
- **Short tracks:** Gatefold does not show a track that would stay on the
  screen for less than approximately 15 s. This rule applies in two cases:
  - The refresh would complete late. This is a change without anticipation,
    with less than `T_refresh + 15 s` of the track left.
  - The track itself is shorter than that limit (interludes, skits).

  In these cases, Gatefold anticipates the track after the short track. This
  needs 2 or more entries in the queue. If there is no up next, Gatefold shows
  the short track, so that the screen does not show old content. The Now
  screen of the web UI lists each track that Gatefold did not show, so the
  owner can see the reason.
- **Settle delay:** after a change without anticipation (a manual skip),
  Gatefold waits approximately 3 s before the refresh. When the owner skips
  several tracks quickly, this delay prevents extra refreshes.
- **Same-content check:** if the new frame has the same hash as the current
  frame, Gatefold does not do the refresh.
- **Album mode** (setting, off by default): Gatefold shows only the album art,
  the album and the artist. When the owner plays a full album, the screen does
  not change at each track. For video, "series mode" shows only the series
  poster.
- **A change to up next alone never causes a refresh.** Gatefold shows up next
  only as part of a refresh for a track change.
- **No progress bars.** A progress bar needs refreshes during playback.
- **Quiet hours:** no refreshes at night (default 23:00–07:00). The slideshow
  stops. A setting can also stop now playing. *Status: done (Settings,
  `quiet`). The polls do not slow down during quiet hours yet.*
- At shutdown, or after a long idle time, the last image stays on the screen.
  E-paper keeps the image with no power.

### 5.4 Photo slideshow

- Settings:
  - interval: default 15 min, minimum 2 min
  - order: shuffle (no photo shows again until all photos showed), or upload
    order
  - fit mode: **fill** crops the photo to the aspect ratio of the screen,
    around a focus point. **Fit** adds borders in a palette colour that the
    owner selects.
- When playback ends, Gatefold shows the photo that playback interrupted.
- Optional: a small caption (photo name or date) in a corner.
- Stretch goal: on a landscape screen, show two portrait photos side by side.
  On a portrait screen, show two landscape photos, one above the other.

### 5.5 Orientation

- The first release supports landscape (1600 × 1200) and portrait
  (1200 × 1600). Orientation is a setting (0°, 90°, 180° or 270°). The owner
  can hang the frame in each direction, with the cable on any side.
- At upload, Gatefold makes the two frames for each photo. Each frame has its
  own crop focus. A change of orientation is immediate. After a profile
  change, Gatefold processes the originals again in the background.
- Each now-playing layout has a landscape version and a portrait version.

### 5.6 Now-playing layouts

**Status:** selected on 2026-12-19. The first release has four music
layouts. The owner selects one in Settings. Each layout is a function in
`gatefold-render`, so the choice does not change the architecture.

**Status on 2026-12-19:** the four music layouts are in
`gatefold-render/src/nowplaying.rs`, with landscape and portrait versions.
The panel test is next.

**Requirements from the owner (2026-12-19):**

- Films and TV episodes from Jellyfin (and Plex) have their own layouts.
- Podcast episodes (Spotify, Audiobookshelf) have their own layout.
- Audiobooks have their own layout. Audiobookshelf is a new service, after
  the current services. Status: the service is done (2026-12-19). The
  layouts are done (2026-12-19): Listing and Off the shelf for audiobooks,
  Admit One and Listing for podcasts, in `gatefold-render/src/spoken.rs`.
  The film and TV layouts are done (2026-12-19): Pick of the day, Lobby
  one-sheet and Rental tape, in `gatefold-render/src/video.rs`.
- Each of these layouts has a landscape and a portrait version.
- The design of these layouts comes after the music panel test.

| Layout | Idea | Default |
|---|---|---|
| **Tour Bill** | A screenprinted gig poster. The ground is one solid ink from the cover. The cover is the poster image, and the title is in very large condensed capitals. The queue is a list of tour dates: NOW, NEXT, THEN | Yes |
| **Centre Label** | A record half out of its sleeve. The cover is the sleeve on the left. A black disc comes out to the right. Its centre label is one solid ink from the cover, with the title and the artist on it. The rim text shows the side, the speed and the next track | No |
| **Riso Print** | The six inks as risograph spot colours on white. The cover has a frame in a spot ink, a small distance out of register. The title is in two spot inks | No |
| **Standard** | The cover in the centre, on a dark blur of the cover, with the title and the artist below. This is the family of the owner's earlier Shelf layout | No |

Rules for the four layouts:

- **No account names.** The panel never shows the name of an account or a
  user. When a layout shows the source, it shows only the service name, for
  example "Spotify".
- **No grey** in the layout itself: black, white and solid fields of one
  ink. Only the cover and the Standard blur need dithering.
- **Constant slots:** the cover, the text lines and the shapes stay in the same
  place from track to track. A refresh changes the content, not the layout.
- **States in words:** PAUSED, NEXT and QUIET HOURS are words on the panel,
  never a colour only.
- The Standard blur dithers to noise if Gatefold uses it as it is. Gatefold
  must make it darker and decrease its detail and saturation before
  dithering. We will check the result on the panel.

The sections below are the earlier candidates. Shelf is now part of
Standard. Classic, Liner and Sleeve can become more layouts later.

#### Shelf (music)

The owner made this layout on this panel for an earlier version of the
project. We keep the photo of it privately, not in the repository.

```
┌──────────────────────────────────────────────────────────┐
│             ┌────────────────────────┐                   │
│             │                        │                   │
│ ┌─────────┐ │                        │ ┌─────────┐       │
│ │previous │ │      current art       │ │  next   │       │
│ │ (cut by │ │      ~1000 × 1000      │ │ (cut by │       │
│ │  edge)  │ │      with shadow       │ │  edge)  │       │
│ └─────────┘ │                        │ └─────────┘       │
│  Prev title │                        │  Next title       │
│  Artist     └────────────────────────┘  Artist           │
│                   TITLE OF THE TRACK                     │
│                      Artist Name                         │
└──────────────────────────────────────────────────────────┘
```

- The **current cover** is large, in the centre, with a soft drop shadow.
- The **previous** and **next** covers are smaller (~55–60 % scale). They are
  at the vertical centre and go off the left and right edges. Their title and
  artist are below them in smaller text. The edges also cut this text.
- The **title** (bold) and the **artist** are in the centre, below the current
  cover.
- The **background** is a strong blur of the current cover. Gatefold makes it
  darker and less saturated, so it looks like a tinted dark grey. The light
  text is on this background. The covers look like records on a shelf. A blur
  keeps only large areas of colour, and the panel dithers these areas well.
- **Previous** is the last item that Gatefold showed for this account. It needs
  no API call. **Next** comes from the queue. If one of the two is missing,
  that space stays empty and the current cover stays in the centre.
- At each track change, the shelf moves one position. This agrees with the
  anticipation in §5.3: the next cover is on the screen before it moves to the
  centre.
- **Portrait:** the same layout, but vertical. The current cover is in the
  centre at full width. The previous and next covers come in from the top and
  bottom edges. The text is below the current cover.

#### Classic (music)

```
┌──────────────────────────────────────────────────────────┐
│ ┌──────────────────────────┐                             │
│ │                          │   TITLE OF THE TRACK        │
│ │       album art          │   Artist Name               │
│ │       1100 × 1100        │   Album · 1997              │
│ │                          │   Up next                   │
│ │                          │   Next Title — Next Artist  │
│ └──────────────────────────┘   ● Spotify                 │
└──────────────────────────────────────────────────────────┘
```

Portrait: the square art is at the top, and the text is below it.

#### Other candidates (music)

- **Liner:** black text on a white background, as on the liner notes of a
  record. The cover is on the left, with a thin border. The title, artist,
  album and year are in large text on the right. Black on white is the
  sharpest result that this panel can give.
- **Sleeve:** the cover fills the full height on the left (1200 px). The right
  side is a solid area in one palette colour that Gatefold selects from the
  cover. Solid areas need no dithering, so they give the strongest colour on
  Spectra 6.

#### Poster (video)

```
┌──────────────────────────────────────────────────────────┐
│ ┌────────────────┐                                       │
│ │                │   SERIES NAME                         │
│ │                │   S2 · E5  Episode Title              │
│ │    poster      │   2019 · 48 min                       │
│ │    ~780×1170   │                                       │
│ │                │   Up next                             │
│ │                │   S2 · E6  Next Episode               │
│ └────────────────┘   ● Jellyfin                          │
└──────────────────────────────────────────────────────────┘
```

- **Portrait:** the 2:3 poster fills most of the 3:4 screen. A text band is
  below the poster. This is the best fit for a poster.
- **Full-bleed (optional):** the landscape backdrop fills the screen. The text
  is on a solid band.

#### Rules for all layouts

- **Gatefold never dithers text.** When dithering touches anti-aliased text
  edges, they become noise. Gatefold draws text after dithering, directly into
  the palette buffer, as solid white or black pixels. The minimum text size is
  ~28 px. On a busy background, a solid or dark band goes behind the text.
- **Colour:** small coloured text looks bad on colour e-paper. Gatefold uses
  colour only for accents.

### 5.7 Physical buttons

*Status 2026-12-19: done. Player control works for Spotify (Premium) and
Jellyfin. Other services have no player control.*

The owner sets the action of each button (A, B, C, D) in Settings. Each
button has its label and a menu of actions. The default for each button is
**No action**.

| Action | What it does |
|---|---|
| No action | Gatefold ignores the button |
| Play or pause | Play or pause the account that has the frame |
| Next | The next photo. During now playing: the next track or episode |
| Previous | The previous photo. During now playing: the previous track or episode |
| Refresh the screen | Draw the current picture again, for example to clear a ghost image |
| Start quiet hours now | Quiet hours start now and stop at the next end time |
| Stop quiet hours now | Quiet hours stop now and start again at the next start time |
| Show photos | Stop now playing for 30 minutes and show photos |
| Next layout | Show the next now-playing layout for the scene type |
| Change orientation | Change between landscape and portrait, after the owner turns the frame |
| Show the web address | Show the address and a QR code for the web UI |

Notes for the design:

- **Media control needs the service.** Play or pause, Next and Previous
  during now playing work only where the service lets Gatefold control the
  player:
  - Spotify: yes, but the login needs the `user-modify-playback-state`
    scope. Linked accounts must log in again.
  - Jellyfin: yes, with the session commands of the server.
  - Plex: only for players that accept remote control. Not all players do.
  - Navidrome, Audiobookshelf, Last.fm and ListenBrainz: no. The button then
    does nothing, and the web UI says so next to the menu.
- **A long push** (more than 1 second) can have a second action for each
  button. This is optional.
- **Feedback.** A refresh takes 14 to 26 seconds. During a refresh, Gatefold
  keeps only the last push of each button, and does the action after the
  refresh. The web UI shows the last button push.
- **Pins.** A = BCM 5, B = BCM 6, C = BCM 25, D = BCM 24 (§2). They are
  active-low with pull-ups. `gatefold-panel` already uses `gpiocdev`.
  Gatefold debounces each push (50 ms).
- The frame of the owner must give access to the buttons, for example
  with holes or with button extensions.

## 6. Image pipeline

1. **Decode** the photo at a smaller scale (JPEG DCT scaling or `zune-jpeg`),
   to approximately 2× the target size. Never decode a 48 MP image at full size
   on the Pi.
   - **HEIC/HEIF:** Gatefold uses the system `libheif`. *Status: done. The
     photo worker runs `heif-dec` (package `libheif-examples`) in a separate
     process, not `libheif-rs`. Then the cross-compile needs no libheif, and
     the decoder memory goes back to the system when `heif-dec` stops.*
     libheif cannot decode at a smaller scale.
     - A 12 MP HEIC uses approximately 36 MB during the decode. This is
       acceptable.
     - A 48 MP HEIC uses approximately 150 MB. Gatefold decodes large HEIC
       files alone in the queue. It has a pixel limit, and it shows a clear
       error above that limit.
     - On an iPhone, the browser frequently converts the photo to JPEG before
       the upload. Exports from desktop computers usually stay HEIC.
   - Gatefold also accepts JPEG, PNG and WebP.
2. **Apply the EXIF orientation.** Then crop (fill) or fit the photo for each
   screen orientation.
3. **Tone:** increase saturation and contrast a little. The panel profile sets
   the values. Adjustments for each photo can come later.
4. **Dither** to the measured palette of the panel, in a perceptual colour
   space (OKLab).
   - Floyd–Steinberg is the baseline.
   - Compare Atkinson and blue-noise ordered dithering for photos.
   - Pimoroni mixes saturated and desaturated palettes at 0.5 saturation. This
     is a good start value before we measure the panel.
5. **Store** the packed 4 bpp frames (960 KB each) and a WebP preview of the
   *dithered* result. The UI then shows the result as it will look on the
   panel.

Album art and posters go through the same pipeline at render time. Gatefold
keeps the dithered art in a cache, by key. When an album plays again, its art
is ready immediately.

## 7. Web UI

The UI has four screens. The UI is phone first, and the desktop has a wider
version of the same screens. The visual world is black and white, with the
six inks only for status marks (§10, 2026-12-19). It does not use the
Paperphase look.

1. **Now:**
   - a live preview of the panel (the dithered image)
   - the active account
   - the frame for the next refresh
   - the short tracks that Gatefold did not show
2. **Photos:**
   - drag-and-drop or multi-file upload, with the progress and queue position
     of each file
   - a grid of dithered thumbnails
   - enable, disable and delete
   - a focus point for each orientation
3. **Services:** the account list is a **priority list that the owner can
   drag**. Up and down buttons also move the accounts, for keyboard users. Each
   row shows:
   - the status: playing, idle, login necessary, or error
   - the request rate
   - an on/off switch and a menu

   **Add account** opens a list of services: Spotify, Navidrome/Subsonic,
   Jellyfin and Plex. A later release adds Last.fm, ListenBrainz, TIDAL,
   YouTube Music, Amazon Music and Deezer. A bridged service opens its guided
   Last.fm or ListenBrainz flow.
4. **Settings:**
   - screen: orientation, slideshow, now-playing layout (Tour Bill, Centre
     Label, Riso Print or Standard)
   - refresh speed: one setting for now playing (default FAST) and one for
     photos (default NORMAL). Each setting has the values NORMAL, MEDIUM and
     FAST, with the measured time of each value
   - playback: album and series mode, grace periods
   - schedule: quiet hours, time zone
   - device: name and password
   - advanced: panel profile, poll rates

**Access:** LAN only. The owner sets a UI password at the first start, because
the UI has the account tokens.

**API:** each UI action uses a documented JSON API with token auth. Makers can
write scripts for Gatefold. Examples: send a photo from Home Assistant, stop
now playing for a time, or read the current state.

## 8. Security

- Gatefold encrypts tokens and passwords on the disk (AEAD, local key, 0600),
  as Paperphase does. When a service allows tokens or API keys, Gatefold uses
  them and does not store the password.
- After the owner saves a secret, Gatefold never sends it to the browser
  again. The UI masks secret fields. Gatefold never writes secrets to the log.
- Spotify uses PKCE, so the Pi has no client secret.
- API tokens are separate from the UI password. The owner can revoke them. The
  Settings screen lists them.

## 9. Delivery milestones

| # | Milestone | Done when |
|---|---|---|
| 0 | **Panel tests** | Partly done. 2026-12-19: cold and warm refresh times measured for the three speeds (§2). 2026-12-18: EEPROM ID 21 read. A reference test image shown with the Pimoroni library. `show()` 28.1 s. Peak memory 79 MB (Python). 2026-12-19: buttons measured (A=5, B=6, C=25, D=24). The owner says the colours are clear but muted, as expected for Spectra 6. Open: a daylight photo of the panel, to measure the palette. A daylight comparison of the three speeds, to check the default speeds |
| 1 | **Skeleton + Rust driver + simulator** | Done 2026-12-19, except the systemd unit. Rust workspace. The `gatefold-panel` EL133UF1 driver sends the same bytes as the Pimoroni driver and shows the test patterns on the panel. EEPROM detection. The simulator writes PNG files. Panel worker with one frame slot. The systemd unit moves to milestone 2, because it needs the `serve` command |
| 2 | **Photos** | Upload (JPEG, PNG, WebP, HEIC). Processing in a queue. The two orientations. Dithering compared on the real panel. Slideshow. Photos screen. First `serve` command and systemd unit. **Status 2026-12-19:** pipeline, `serve`, API, store, slideshow and systemd unit done. Open: the web UI, the owner password. HEIC done |
| 3 | **Navidrome** | The Subsonic provider works from login to screen. It is the easiest first provider, because it needs no OAuth. Music layouts in the two orientations |
| 4 | **Account selection + Services screen** | Many accounts. Priority by drag. Grace and stickiness rules. Status of each account |
| 5 | **Spotify (direct)** | Guided Client ID setup. PKCE with a pasted code. Queue for up next. Pre-render and anticipation. Short-track rules. A test of several days on a real account sets the default idle poll rate |
| 6 | **Jellyfin + Plex** | The two providers. Video layouts (poster, series and episode). Series mode. Plex PIN link |
| 7 | **Last.fm and ListenBrainz** | Two providers that read the scrobble feed of a user. Then services with no now-playing API (TIDAL, YouTube Music, Amazon Music, Deezer) show through a bridge. A track with no usable art shows the typeset cover. **Status 2026-12-19:** both providers done. Open: a release key for Last.fm, a test with a real Last.fm key |
| 8 | **Finish + release** | Album mode and series mode (done 2026-12-19). Buttons (§5.7, done 2026-12-19). Quiet hours (done 2026-12-19). HEIC (done 2026-12-19). API tokens. First-start password. JSON API documents. Install script, CI and a signed release package. Documentation (below). A Gatefold page on oddorbit.software |

**Release documentation.** Gatefold follows Paperphase:

- **User documentation:** real instructions for owners. Install, set up the
  Pi, link each service, use the web UI, and find faults.
- **Developer documentation:** the architecture, the crates, the build, the
  tests and the panel driver.
- **README:** a showcase, not a manual. It shows the layouts on the panel and
  the key features. It uses the words that people search for (e-paper,
  e-ink, Spectra 6, Inky Impression, Raspberry Pi, Spotify, Jellyfin, Plex,
  Navidrome, Audiobookshelf, now playing, photo frame). It links to the
  documentation.
- **Website:** add Gatefold to oddorbit.software (the site is in
  `../oddorbit.software`).

### Maybe later

These features are not planned. We can add them if owners ask.

The full list of possible features, with services and photo sources, is
in `possible-features.md`.

- **Cover-art chain:** for a source with no usable art. Gatefold looks in
  MusicBrainz and the Cover Art Archive, then in the iTunes Search API
  (services.md).

## 10. Decisions

- **2026-12-19: four music layouts, with Tour Bill as the default.** The
  owner liked all four directions of the design round (Tour Bill, Centre
  Label, Riso Print, Standard). Thus all four are settings (§5.6).
- **2026-12-19: the panel shows no account names.** It shows only the service
  name, if the layout shows a source.
- **2026-12-19: the web UI has its own quiet visual world.** It is black and
  white, and it uses the six inks only for small solid status marks. The
  panel previews and the photos supply the colour. The structure comes from
  the record world. Each account is a record in a crate (the priority list).
  The refresh speed control shows 33⅓, 45 and 78 for NORMAL, MEDIUM and FAST. The UI is phone first. The UI does not use one of the panel layouts,
  because a preview in a different layout would then clash with the UI.

- **2026-12-18: Gatefold connects to Spotify only directly.** Gatefold uses
  Last.fm and ListenBrainz only as bridges for services that have no
  now-playing API.
- **2026-12-18: each owner makes a Spotify app (Personal tier).** The Business
  tier needs a registered business with KYB verification. Odd Orbit is a
  personal project, not a registered business. The results:
  - up to 6 Spotify users for each app (the owner + 5)
  - the app owner needs Premium
  - all apps of the owner's developer account share one quota

  The connect flow must make the app setup easy.
- **2026-12-18: the Spotify login uses a pasted code (loopback redirect).**
  There is no relay in the first release.
  1. The owner registers `http://127.0.0.1:43117/callback`.
  2. The owner gives access.
  3. The owner copies the final browser address into Gatefold.
  4. Gatefold reads the code from the address and exchanges it with its PKCE
     verifier.

  If this method is too difficult for owners, we can add a relay later.
- **2026-12-18: Jellyfin and Plex are in scope, with video.** For films and TV,
  Gatefold shows the poster of the item that plays.
- **2026-12-18: landscape and portrait in the first release.**
- **2026-12-18: Gatefold accepts HEIC uploads** through the system libheif.
- **2026-12-18: native Rust panel driver.** We use the Pimoroni Python library
  only as a reference in milestone 0.
- **2026-12-18: public release for makers, tinkerers and developers.**
- **2026-12-18: the owner's panel is the Spectra 6 13.3", EEPROM `display_variant`
  21** (side buttons, written on 2025-08-15). We read this value from the
  EEPROM.
- **2026-12-18: licence PolyForm Noncommercial 1.0.0**, the same as Paperphase
  (`LICENCE.md`). The driver port keeps the Pimoroni MIT notice.
- **2026-12-18: the repository is `Odd-Orbit-Software/Gatefold` on GitHub.**
- **2026-12-19: button pins A = BCM 5, B = BCM 6, C = BCM 25, D = BCM 24.**
  The owner pushed the buttons from D to A, and we recorded the pins.
- **2026-12-19: the buttons are a setting** (§5.7). The owner sets an action
  for each button. This replaces the decision of the same day to drop the
  buttons.
- **2026-12-19: Last.fm and ListenBrainz are planned features** (milestone
  7). The cover-art chain is a "maybe later" feature.
- **2026-12-19: no Plex up next, and no OpenSubsonic API key.** Plex up next
  depends on the client. The owner decided that a Subsonic API key adds
  little: Gatefold keeps the password encrypted, as it keeps other logins.
- **2026-12-19: write all documentation in Simplified Technical English
  (ASD-STE100).**
- **2026-12-19: the refresh speed is a setting for each scene type.** The
  defaults are FAST for now playing and NORMAL for photos. (The first default
  for now playing was MEDIUM. The owner changed it to FAST on the same day.) A comparison of
  the speeds on the panel in daylight, with photos and album art, can change
  these defaults.

## 11. Open questions for the owner

1. **Layouts:** decided on 2026-12-19 (§5.6). We must still check each layout
   on the panel, in daylight, with real covers.

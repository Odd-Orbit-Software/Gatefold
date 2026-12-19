# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

The same stack as Paperphase: plain TypeScript, built with esbuild, with no
framework. The Rust binary embeds the built files and serves them. The owner
confirmed this on 2026-12-19.

The panel scenes are not web pages. The `gatefold-render` crate draws them in
Rust into a six-colour frame. The simulator writes the same frame as a PNG.

## Users

Makers, tinkerers and developers who build a Gatefold frame from a Raspberry
Pi Zero 2 W and a Pimoroni Inky Impression 13.3". The frame hangs or stands in
a home. Two groups of people see Gatefold:

- **The owner** sets it up and uses the web UI on the local network. The owner
  uses a phone first: for example, to upload photos from the camera roll or
  to look at what is on the frame. The desktop browser gets a wider version
  of the same UI (confirmed 2026-12-19).
- **Everybody in the room** sees the panel. They do not touch it. They look at
  it from across the room, often for a few seconds only.

## Product Purpose

Gatefold makes a colour e-paper frame that knows what plays in the home. When
nothing plays, it shows the owner's photos, one after another. When a linked
account plays music, it shows the album art, the artist, the title and, if the
service gives it, the next item. For films and TV, it shows the poster.

Success: the frame looks like a printed object on the wall, not like a
screen. The owner sets it up once and then forgets the UI.

## Positioning

- It shows now playing from **many accounts and services at the same time**,
  in a priority order that the owner sets by drag and drop.
- Its design starts from the real limits of a six-colour e-paper panel: 8–26 s
  for each refresh, six inks, no backlight. It anticipates track changes, so
  the art changes near the start of the song.
- It is open, local and scriptable: a documented JSON API, no cloud service,
  and each owner uses their own service credentials.

## Operating Context

- **Panel:** 1600 × 1200 px, E Ink Spectra 6 (black, white, yellow, red,
  blue, green). Landscape or portrait. One full refresh takes approximately
  8–26 s, by speed and idle time. The panel holds the image with no power. It
  is lit by room light only, often warm light in the evening.
- **Web UI:** LAN only, with a password. Phone first, desktop too.
- **Content:** album art from Spotify, Navidrome/Subsonic, Jellyfin and Plex.
  Film and TV posters from Jellyfin and Plex. Photos that the owner uploads
  (JPEG, PNG, WebP, HEIC).
- **Physical buttons:** four buttons on the side of the panel (A–D). Their
  use is a stretch goal.

## Capabilities and Constraints

Read `docs/planning/plan.md` for the full list. The design constraints are:

- Gatefold never dithers text. It draws text as solid pixels after dithering.
  The minimum text size on the panel is approximately 28 px. Colour is for
  accents only, not for small text.
- Each change to the panel costs a full refresh, so the panel content changes
  rarely. There is no animation on the panel.
- The web UI has four screens: Now, Photos, Services and Settings. Services
  is a priority list that the owner can drag. Up and down buttons also move
  the accounts, for keyboard users.
- The Pi Zero 2 W has 512 MB of RAM. The UI must be small.
- **Undecided:** the now-playing layouts. The plan lists Shelf, Classic,
  Liner, Sleeve and Poster as candidates (plan §5.6).
- **Undecided:** the palette as measured on the real panel. The current
  palette is a placeholder from Pimoroni.

## Brand Commitments

- Name: Gatefold (a record sleeve that opens like a book). Made by Odd Orbit
  Software. A sibling of Paperphase.
- Gatefold has its **own visual world**. It does not use the Paperphase warm
  paper and green look (owner decision, 2026-12-19). Paperphase is a reference
  only.
- The documentation uses ASD-STE100 Simplified Technical English.

## Evidence on Hand

- The owner made a music layout for this panel for an earlier version of the
  project (the "Shelf" layout in plan §5.6). The photo of it stays private. It
  must not go into the repository.
- Measured refresh times and panel photos are in `docs/planning/plan.md` and
  `docs/design/panel.md`.
- There are no users, testimonials or screenshots yet. Do not invent them.

## Product Principles

1. **The frame is the product.** The panel must look like a printed object
   from across the room. The web UI only serves it.
2. **Design for six inks.** Each layout must look good after dithering to the
   Spectra 6 palette, not only in a full-colour mock.
3. **Set up once, then forget.** The UI is for setup and small changes, not
   for daily use.
4. **Honest about the hardware.** The UI shows the real panel state, the real
   refresh times and the real account status.
5. **Local and open.** No cloud service is necessary. Makers can script every
   action through the API.

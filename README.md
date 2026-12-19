# Gatefold

Gatefold is a colour e-paper frame for a Raspberry Pi. When nothing plays, it
shows the photos that you upload from your browser, one after another.

When one of your linked accounts plays music, Gatefold shows the album art,
the artist and the title. For a film or a TV episode, it shows the poster.
When the service gives the next item, Gatefold shows that item too.

- **Hardware:** a Pimoroni Inky Impression 13.3" (Spectra 6, 1600 × 1200) on a
  Raspberry Pi Zero 2 W. Landscape or portrait. A native Rust panel driver.
- **Sources:** Spotify, Navidrome and other Subsonic servers, Jellyfin and
  Plex (music and video). A later release adds Last.fm and ListenBrainz for
  services that have no public now-playing API (TIDAL, YouTube Music, Amazon
  Music, Deezer).
- **Setup:** you do all setup in a web UI on your local network. Link
  accounts, drag them into priority order and upload photos (JPEG, PNG, WebP,
  HEIC). A documented JSON API lets you write scripts for Gatefold.

Gatefold is for makers, tinkerers and developers. Status: planning. Read
[docs/planning/plan.md](docs/planning/plan.md).

[Licence](LICENCE.md): PolyForm Noncommercial 1.0.0.

A sibling of [Paperphase](https://github.com/Odd-Orbit-Software/Paperphase).
Made by Odd Orbit Software.

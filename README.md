# Gatefold

A colour e-paper frame for a Raspberry Pi. When nothing is playing, Gatefold
cycles through photos you upload from your browser. When one of your linked
accounts starts playing, it shows the album art, artist and title, or the
poster for a film or TV episode, plus what's up next where the service
reports it.

- **Hardware:** Pimoroni Inky Impression 13.3" (Spectra 6, 1600 × 1200) on a
  Raspberry Pi Zero 2 W. Landscape or portrait. Native Rust panel driver.
- **Sources:** Spotify, Navidrome and other Subsonic servers, Jellyfin and
  Plex (music and video). Later, Last.fm and ListenBrainz will cover services
  with no public now-playing API (TIDAL, YouTube Music, Amazon Music, Deezer).
- **Setup:** everything is done in a web UI on your local network. Link
  accounts, drag them into priority order and upload photos (JPEG, PNG, WebP,
  HEIC). A documented JSON API lets you script it.

Built for makers, tinkerers and developers. Status: planning. See
[docs/planning/plan.md](docs/planning/plan.md).

[Licence](LICENCE.md): PolyForm Noncommercial 1.0.0.

A sibling of [Paperphase](https://github.com/Odd-Orbit-Software/Paperphase).
Made by Odd Orbit Software.

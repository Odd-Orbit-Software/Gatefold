<img src="web/src/icon.svg" alt="Gatefold logo" width="64" height="64">

# Gatefold

[![Latest Gatefold release](https://img.shields.io/github/v/release/Odd-Orbit-Software/Gatefold?sort=semver&label=release)](https://github.com/Odd-Orbit-Software/Gatefold/releases)
[![CI on main](https://github.com/Odd-Orbit-Software/Gatefold/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/Odd-Orbit-Software/Gatefold/actions/workflows/release.yml?query=branch%3Amain)
[![Docs](https://img.shields.io/badge/docs-read-c3312d)](https://odd-orbit-software.github.io/Gatefold/)

Hang your photos on the wall, and see the record sleeve when the music
starts. Gatefold turns a Raspberry Pi and a colour e-paper panel into a
photo frame. When you play music or a film, the frame shows it.

![Now playing in the Tour Bill layout: a rainy city at night as the cover, the title in large capitals, and the next two tracks.](docs/images/panel-music-tour-bill.jpg)

- **Your photos, in six or seven inks.** Upload from your phone. Gatefold
  crops each photo for landscape and portrait, and dithers it for the inks
  of your panel.
- **Now playing from your own services.** Spotify, Navidrome, Jellyfin,
  Plex, Audiobookshelf, Last.fm and ListenBrainz. Music, audiobooks,
  podcasts, films and TV each have their own layouts. Some are flat, like
  a print. Others are objects, such as a record sleeve, a library book or
  a portable television.
- **Set it up from your browser.** Put your accounts in priority order and
  set quiet hours. Give each of the four side buttons an action, such as
  next track or a QR code for the web address. Install new releases from
  the same page.

[Install on a Raspberry Pi](https://odd-orbit-software.github.io/Gatefold/usage/install-pi/)
or [read the handbook](https://odd-orbit-software.github.io/Gatefold/).
Gatefold runs on a Raspberry Pi Zero 2 W with a Pimoroni Inky Impression
panel:

| Panel | Inks | Tested on a panel |
|---|---|---|
| Inky Impression 13.3" | Spectra 6 | Yes |
| Inky Impression 5.7" | 7 colours | Yes |
| Inky Impression 7.3" | Spectra 6 or 7 colours | No |
| Inky Impression 4" | Spectra 6 or 7 colours | No |

The pictures on this page are from the 13.3" panel. A smaller panel has
four layouts for music, each in an arrangement for its size. It shows
the other kinds in Standard. For a panel that is not tested, Gatefold
sends the same data as the Pimoroni driver, but nobody saw the result on a
panel. If you have one, tell us what you see.

[User guide](https://odd-orbit-software.github.io/Gatefold/) · [Developer guide](https://odd-orbit-software.github.io/Gatefold/design/developer-guide/) · [API](https://odd-orbit-software.github.io/Gatefold/design/api/) · [Releases](https://github.com/Odd-Orbit-Software/Gatefold/releases) · [Changelog](changelog.md) · [Licence](LICENCE.md)

Gatefold is a sibling of [Paperphase](https://github.com/Odd-Orbit-Software/Paperphase).
It is free for personal and other noncommercial use under the PolyForm
Noncommercial 1.0.0 licence.

---

<a href="https://oddorbit.software"><img src="docs/images/odd-orbit.png" width="48" height="48" alt="Odd Orbit Software"></a>

Made by [Odd Orbit Software](https://oddorbit.software).

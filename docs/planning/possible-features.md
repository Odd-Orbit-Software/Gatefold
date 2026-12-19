# Possible features

These features are not planned. This document records them so that we can
select from them later. Each feature that we select moves into
`plan.md`, with a decision.

Each entry gives the value for owners and the work or the risk. The limits
of the Pi Zero 2 W (512 MB) and of a slow e-paper panel apply to each
entry.

Recommended first: Home Assistant, Immich, vinyl mode and button
webhooks.

## Services

### Good fits

- **Home Assistant.** Gatefold reads a `media_player` entity. One provider
  then shows each player that Home Assistant knows: Sonos, Apple TV,
  Chromecast, Music Assistant, Kodi and more. Many makers already use Home
  Assistant. Recommended.
- **Sonos.** Sonos has a local API that gives now playing, the cover art
  and the queue. With the queue, album mode shows the album from the first
  track.
- **MPD, Volumio, moOde and Lyrion (Squeezebox).** These are the audio
  players that run on a Raspberry Pi. They are local and need no account.
  They give the queue.
- **Emby.** Its API is almost the same as the Jellyfin API. The provider
  can be a variant of the Jellyfin provider.
- **Kodi.** A local JSON-RPC API for films, TV and music.

### Possible, with more work

- **Chromecast and Google Cast.** A Cast device tells what each app plays,
  also YouTube Music, which has no API. Gatefold needs the Cast protocol
  and device discovery on the network.
- **Trakt.** A watch history for films and TV. Through the Trakt plugins of
  other apps, it is a bridge for video, as Last.fm is for music.
- **Roon.** Popular with audiophiles. The Roon extension API is for
  Node.js, which is too heavy for a Pi Zero 2 W.

### Not possible

Apple Music, TIDAL, Deezer and YouTube Music have no now-playing API.
Last.fm and ListenBrainz already show them as bridges.

## Photo sources

- **Immich.** The self-hosted photo library that most makers use. Gatefold
  shows an Immich album and keeps it in sync. Recommended.
- **A shared folder** (SMB, Nextcloud or WebDAV). The owner puts photos in
  a folder, and the frame adds them.
- **iCloud shared albums.** A public share link gives a feed that Gatefold
  can read.

Google Photos closed most of its API. We do not plan it.

## Photo features

- **Collections and schedules.** A different set of photos for each time of
  day or each day of the week. For example, family photos in the morning
  and art in the evening.
- **On this day.** Gatefold prefers the photos from this date in earlier
  years. It reads the date from the EXIF data.
- **Two portraits side by side.** Two portrait photos fill a landscape
  frame. Gatefold does not crop one portrait photo.
- **Captions.** The date, and as an option the place. The place comes from
  the GPS data of the photo. Thus this option is off by default, for
  privacy.

## Now-playing features

- **Vinyl mode ("now spinning").** The owner selects a record in the web UI
  or with a button. The frame shows it while the turntable plays. This
  feature agrees with the name Gatefold. Recommended. A later step: a USB
  microphone and AcoustID identify the record.
- **Recently played.** When nothing plays, a grid of the last covers shows
  as a card between the photos.
- **A weekly listening card.** The top album and the top artist of the
  week, from Last.fm or ListenBrainz. It shows one time each day.

## Features for makers

- **Button webhooks.** A button action calls an address that the owner
  sets, for example to turn on a light. Gatefold can also send each button
  push to Home Assistant as an event. Recommended.
- **Updates from the web UI.** With signed release packages, the frame can
  update itself.
- **Back up and restore the settings.**
- **Share to Gatefold.** On a phone, the owner shares a photo from the
  photos app to the frame. The web UI must be an installed web app (a share
  target) for this.

## Maybe later (from the plan)

- **Cover-art chain.** For a source with no usable art, Gatefold looks in
  MusicBrainz and the Cover Art Archive, then in the iTunes Search API.

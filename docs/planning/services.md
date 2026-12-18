# Music services: what each one allows

Researched 2026-12-18. Service APIs change often (Spotify changed its developer
rules three times in 2026). Check this again before building each provider.

## Summary

| Service | Login in the Gatefold UI | Now playing | Up next | Tier |
|---|---|---|---|---|
| Spotify (direct only) | OAuth (PKCE) with the owner's own Client ID | `GET /v1/me/player/currently-playing` | `GET /v1/me/player/queue` | 1 |
| Navidrome / Subsonic / OpenSubsonic (Gonic, Airsonic, Ampache…) | Server URL + username + password (or API key) | `getNowPlaying` | `getPlayQueue` (only when the player saves its queue) | 1 |
| Jellyfin (music + video) | Server URL + username + password → access token | `GET /Sessions` → `NowPlayingItem` | `NowPlayingQueue` on the session | 1 |
| Last.fm | Username (public profile); optional web auth | `user.getRecentTracks`, track flagged `nowplaying` | None | 1 (bridge) |
| ListenBrainz | Username (+ optional user token) | `GET /1/user/{user}/playing-now` | None | 2 (bridge) |
| Plex (music + video) | plex.tv PIN link (`plex.tv/link`), no redirect needed | `GET /status/sessions` | Play queue, where exposed (to verify) | 1 |
| TIDAL | Via Last.fm (TIDAL scrobbles to Last.fm natively) | Via Last.fm | None | Bridge |
| Deezer | Via Last.fm (native scrobbling) | Via Last.fm | None | Bridge |
| YouTube Music | Via Last.fm/ListenBrainz using a scrobbler app (Web Scrobbler browser extension, Pano Scrobbler on Android) | Via bridge | None | Bridge |
| Amazon Music | Via Last.fm using Web Scrobbler (web player only) | Via bridge | None | Bridge, limited |

"Bridge" means Gatefold connects to Last.fm or ListenBrainz and the UI shows
the account as, for example, "TIDAL (via Last.fm)". The connect flow explains
the one-off step in the other app (turn on Last.fm scrobbling in TIDAL, or
install a scrobbler for YouTube Music).

## Spotify

- Scopes: `user-read-currently-playing`, `user-read-playback-state`.
- **Tiers (Dec 2026):** Development Mode is now the **Personal tier**: "The
  app owner and up to five other Spotify users", the app owner needs Premium,
  up to 25 Client IDs per developer account, and one quota shared across all of
  that account's apps (the numbers are unpublished). Extended Quota is now the
  **Business tier**: the 250k-MAU requirement was removed. It now requires a
  registered business, KYB verification and integration approval. New terms
  apply to everyone from 2027-01-07.
- **Plan:** each owner creates their own Spotify app and pastes its Client ID
  into Gatefold. PKCE needs no client secret, so the Pi never stores one. One
  Client ID covers the household (up to 6 people). The connect page walks the
  owner through creating the app, with copy-ready values. A shared Business-tier
  app is ruled out: it needs a registered business, and Odd Orbit is a
  personal project (decided 2026-12-18).
- **Direct only:** Spotify is not offered through Last.fm or ListenBrainz.
  Those bridges lose pause state and up next, and Spotify's feeds into them are
  known to lag.
- **No push:** no webhook or event API exists, as of the Dec 2026 changelog.
  Spotify Soloist is a headless player, not an event feed. The only push
  channel is the private one Spotify's own clients use, which is off-limits
  (terms, fragility). Polling plus timing logic is in plan.md §5.1a and §5.3.
- **Redirect URIs:** Spotify accepts plain `http` only for loopback literals
  (`http://127.0.0.1:PORT/...`), not a LAN address such as
  `http://192.168.1.20:8080`, and not `localhost`. Two ways to finish the login:
  1. **Paste-back (chosen for the first release):** register
     `http://127.0.0.1:43117/callback`. After consent, the browser lands on a
     page that won't load. The owner copies that address into Gatefold, and
     the Pi exchanges the code using its PKCE verifier. Works on day one.
  2. **Relay (possible later, not planned):** register an HTTPS relay such as
     `https://auth.gatefold.oddorbit.software/spotify/callback`. The relay
     stores nothing and only redirects the browser back to the Pi's LAN
     address carried in `state`. It can't exchange the code because the PKCE
     verifier never leaves the Pi. This reuses the Paperphase Google
     callback pattern, but is much simpler (no secrets on the server).
- Polling: see plan.md §5.1a (5 s while playing or recently active, 10 s
  idle, a poll timed for the track end). `429` with `reason: QUOTA_EXCEEDED`
  means stop until `Retry-After`. A plain `429` means back off and retry a few times. Use `additional_types=track,episode` for podcasts.
- Art: `item.album.images` (640 px is enough for an 1100 px slot after
  upscaling and dithering. Note this when testing quality).

## Navidrome and Subsonic

- Login with the server URL, username and password. Subsonic token auth is
  `t = md5(password + salt)`, which still requires storing the password
  (encrypted). Prefer the OpenSubsonic `apiKey` extension when the server
  advertises it (`getOpenSubsonicExtensions`), and don't store the password.
- `getNowPlaying` lists every user's current playback. Filter by the linked
  username, and treat `minutesAgo` above a threshold as stale.
- `getPlayQueue` gives the saved queue and the `current` id, but only when the
  player saves it (Feishin, Symfonium and Substreamer can). Show "up next"
  only when the queue's current entry matches now playing.
- Art: `getCoverArt?id=…&size=1200`.
- Several servers and several users on one server are separate accounts.

## Jellyfin

- `POST /Users/AuthenticateByName` returns an access token. Don't store the
  password.
- `GET /Sessions?activeWithinSeconds=60` and filter to the linked user's
  sessions that have `NowPlayingItem`. `PlayState.IsPaused` gives the paused
  state. `NowPlayingQueue` plus the current index gives up next.
- **Video:** `NowPlayingItem.Type` is `Movie`, `Episode`, `Audio` and so on.
  - Movie poster: `/Items/{Id}/Images/Primary`
  - Episode: prefer the series poster (`SeriesId` + `SeriesPrimaryImageTag`)
    over the episode still
  - Full-bleed layout: `/Items/{Id}/Images/Backdrop`
  - Request with `?maxHeight=1600&quality=90`
- To verify: whether a non-admin user's token can see its own sessions through
  `/Sessions`.

## Plex

- **Login without a redirect:** `POST https://plex.tv/api/v2/pins` returns a
  code. The owner enters it at `plex.tv/link`. Gatefold polls the pin until it
  carries an auth token. Then `GET plex.tv/api/v2/resources` lists the servers,
  and the owner picks one, plus a connection URL (local preferred).
- `GET {server}/status/sessions` lists active sessions with `User`, `Player`
  (`state` = playing, paused or buffering) and the item metadata. Filter by the
  linked user.
- **Limitation to verify:** `/status/sessions` needs the server owner's (admin)
  token. Shared or managed users may not be able to see sessions. If so, the
  owner links once as admin and picks which Plex users this account follows.
- **Art:**
  - music: `thumb` (album)
  - movie: `thumb` (poster)
  - episode: `grandparentThumb` (series poster)
  - backdrop: `art`

  Fetch through `/photo/:/transcode?width=…&height=…&url=…` so the server
  resizes before sending.
- **Up next:** `playQueueItemID` and `/playQueues/{id}` where the client uses a
  play queue (to verify across clients).

## Last.fm and ListenBrainz (bridges)

- Last.fm: `user.getRecentTracks&user=…&limit=2`. The first track has
  `@attr.nowplaying="true"` while playing. Last.fm clears it after the track
  should have ended. Needs Gatefold's own Last.fm API key, which is fine to
  ship. Art URLs are often a placeholder star, so fall back to the cover-art
  lookup below.
- ListenBrainz: `playing-now` needs no auth for public profiles.
  `additional_info` sometimes includes a `release_mbid` for art.
- Neither gives paused state or up next.

## Not feasible natively (as of 2026-12-18)

- **TIDAL:** the developer API (openapi.tidal.com/v2) covers catalogue,
  collections and playlists. It has no playback state, and the community
  request for "now playing" is still open.
- **YouTube Music:** no official API. Unofficial libraries read history, not
  live playback, and break often. Not worth the fragility.
- **Amazon Music:** the Web API (including a v2 "current entity in queue"
  endpoint) is a closed beta. Security profiles must be approved by Amazon
  Music. Revisit if it opens.
- **Apple Music:** MusicKit has recently played but not live now playing.
  Possible later as a bridge.

## Cover-art fallback chain

When a source gives no usable art (bridges, or small images):

1. Image URL from the source, if it's at least 500 px.
2. MusicBrainz release lookup (artist + album), then the Cover Art Archive
   `front-1200`.
3. iTunes Search API (`artworkUrl100` rewritten to 1200 × 1200).
4. Generated placeholder: an artist/title typographic card.

Cache art on disk by key (`artist|album`), with an LRU size cap of about 200 MB.

## Sources

- Spotify: [Feb 2026 developer access update](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security),
  [migration guide](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide),
  [Jul 2026 quota update](https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates),
  [redirect URI rules](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri),
  [Dec 2026 updates](https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers),
  [Dec 2026 changelog](https://developer.spotify.com/personal/documentation/web-api/references/changes/december-2026),
  [access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers),
  [quotas and rate limits](https://developer.spotify.com/documentation/web-api/concepts/rate-limits)
- TIDAL: [community request for now playing](https://github.com/orgs/tidal-music/discussions/10)
- Amazon Music: [Web API overview](https://developer.amazon.com/docs/music/API_web_overview.html),
  [playback overview](https://developer.amazon.com/docs/music/API_playback_overview.html)

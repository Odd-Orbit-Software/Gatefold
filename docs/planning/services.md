# Music and video services: what each service allows

We did this research on 2026-12-18. Service APIs change frequently. For
example, Spotify changed its developer rules three times in 2026. Do this
research again before you build each provider.

## Summary

| Service | Login in the Gatefold UI | Now playing | Up next | Tier |
|---|---|---|---|---|
| Spotify (direct only) | OAuth (PKCE) with the owner's own Client ID | `GET /v1/me/player/currently-playing` | `GET /v1/me/player/queue` | 1 |
| Navidrome / Subsonic / OpenSubsonic (Gonic, Airsonic, Ampache…) | Server URL + username + password (or API key) | `getNowPlaying` | `getPlayQueue` (only when the player saves its queue) | 1 |
| Jellyfin (music + video) | Server URL + username + password → access token | `GET /Sessions` → `NowPlayingItem` | `NowPlayingQueue` on the session | 1 |
| Plex (music + video) | plex.tv PIN link (`plex.tv/link`), no redirect | `GET /status/sessions` | None | 1 |
| Last.fm | Username (public profile). Web auth is optional | `user.getRecentTracks`, track with the `nowplaying` flag | None | 1 (bridge) |
| ListenBrainz | Username (+ optional user token) | `GET /1/user/{user}/playing-now` | None | 2 (bridge) |
| TIDAL | Through Last.fm (TIDAL scrobbles to Last.fm natively) | Through Last.fm | None | Bridge |
| Deezer | Through Last.fm (native scrobbling) | Through Last.fm | None | Bridge |
| YouTube Music | Through Last.fm or ListenBrainz, with a scrobbler app (Web Scrobbler browser extension, Pano Scrobbler on Android) | Through the bridge | None | Bridge |
| Amazon Music | Through Last.fm, with Web Scrobbler (web player only) | Through the bridge | None | Bridge, limited |

A "bridge" account connects Gatefold to Last.fm or ListenBrainz. The UI shows
the account with a name such as "TIDAL (via Last.fm)". The connect flow tells
the owner about the one-time step in the other app. Examples: turn on Last.fm
scrobbling in TIDAL, or install a scrobbler for YouTube Music.

## Spotify

- Scopes: `user-read-currently-playing`, `user-read-playback-state`.
- **Tiers (December 2026):** the **Personal tier** replaces Development Mode.
  Its rules:
  - "The app owner and up to five other Spotify users".
  - The app owner needs Spotify Premium.
  - A developer account can have up to 25 Client IDs.
  - All apps of a developer account share one quota. Spotify does not publish
    the numbers.
- The **Business tier** replaces Extended Quota. Spotify removed the
  250k-MAU requirement. The Business tier now needs a registered business,
  KYB verification and approval of the integration. The new terms apply to
  all developers from 2027-01-07.
- **Plan:** each owner makes a Spotify app and pastes its Client ID into
  Gatefold. PKCE needs no client secret, so the Pi never stores a secret.
  - One Client ID covers a household of up to 6 people.
  - The connect page guides the owner through each step to make the app. It
    gives values that the owner can copy.
  - A shared Business-tier app is not possible. It needs a registered
    business, and Odd Orbit is a personal project (decision of 2026-12-18).
- **Direct only:** Gatefold does not connect Spotify through Last.fm or
  ListenBrainz. Those bridges do not give the pause state or up next. Also,
  reports say that the Spotify feeds into them are frequently late.
- **No push updates:** the December 2026 changelog shows no webhook or event
  API. Spotify Soloist is a headless player, not an event feed. Spotify's own
  clients use a private push channel. Gatefold does not use it, because the
  terms do not allow it and it can stop working at any time. Gatefold polls,
  and uses the timing logic in plan.md §5.1a and §5.3.
- **Redirect URIs:** Spotify accepts plain `http` only for loopback addresses
  (`http://127.0.0.1:PORT/...`). It does not accept a LAN address such as
  `http://192.168.1.20:8080`, or `localhost`. Gatefold can complete the login
  in two ways:
  1. **Paste-back (the decision for the first release):**
     1. The owner registers `http://127.0.0.1:43117/callback` in the Spotify
        app.
     2. After the owner gives consent, the browser opens a page that does not
        load.
     3. The owner copies the address of that page into Gatefold.
     4. The Pi exchanges the code with its PKCE verifier.

     This method needs no server.
  2. **Relay (possible later, not in the plan):** the owner registers an HTTPS
     relay such as `https://auth.gatefold.oddorbit.software/spotify/callback`.
     - The relay stores nothing. It only sends the browser back to the LAN
       address of the Pi, which `state` contains.
     - The relay cannot exchange the code, because the PKCE verifier stays on
       the Pi.
     - This method uses the same pattern as the Paperphase Google callback. It
       is simpler, because the server has no secrets.
- **Polling:** read plan.md §5.1a. In summary, Gatefold polls:
  - every 5 s during playback, and for 20 minutes after playback
  - every 10 s when idle
  - one time at the expected end of each track
  - A `429` with `reason: QUOTA_EXCEEDED` means: stop until `Retry-After`.
  - A plain `429` means: wait for `Retry-After`, then try again, 3 to 5 times
    at most.
  - Use `additional_types=track,episode` to include podcasts.
- **Art:** `item.album.images`. The largest image is 640 px. This size is
  probably sufficient for a slot of 1000–1100 px after scaling and dithering.
  Check the quality on the panel.

## Navidrome and Subsonic

- The owner logs in with the server URL, username and password.
  - Subsonic token auth is `t = md5(password + salt)`. With this method,
    Gatefold must store the password (encrypted).
  - Gatefold does not use the OpenSubsonic `apiKey` extension (decision
    2026-12-19).
- `getNowPlaying` lists the current playback of all users. Keep only the
  entries for the linked username. When `minutesAgo` is more than a limit,
  ignore the entry.
- `getPlayQueue` gives the saved queue and the `current` id. It works only when
  the player saves the queue. Feishin, Symfonium and Substreamer can save it.
  Show "up next" only when the `current` entry of the queue is the item that
  plays now.
- **Art:** `getCoverArt?id=…&size=1200`.
- Each server, and each user on a server, is a separate account.
- **Test result (2026-12-19, Navidrome 0.65.0, local server):** a
  `scrobble` with `submission=false` puts an entry into `getNowPlaying`, and
  Gatefold sees it at the next poll. The entry has no pause state.

## Jellyfin

- `POST /Users/AuthenticateByName` returns an access token. Do not store the
  password.
- Call `GET /Sessions?activeWithinSeconds=60`. Keep only the sessions of the
  linked user that have a `NowPlayingItem`.
  - `PlayState.IsPaused` gives the pause state.
  - `NowPlayingQueue` and the current index give up next.
- **Video:** `NowPlayingItem.Type` is `Movie`, `Episode`, `Audio` or another
  type.
  - Movie poster: `/Items/{Id}/Images/Primary`.
  - Episode: use the series poster (`SeriesId` + `SeriesPrimaryImageTag`).
    Use the image of the episode only when no series poster exists.
  - Full-bleed layout: `/Items/{Id}/Images/Backdrop`.
  - Add `?maxHeight=1600&quality=90` to each image request.
- **To check:** can the token of a user who is not an admin see the sessions of
  that user through `/Sessions`?
- **Test result (2026-12-19, Jellyfin 12.4.0, local server):** a user who is
  not an admin sees the sessions of that user. A test player sent
  `NowPlayingQueue` with `/Sessions/Playing` and `/Sessions/Playing/Progress`,
  but `/Sessions` gave an empty queue. Check up next with real clients
  (Jellyfin web, Finamp, Feishin).

## Plex

- **Login without a redirect:**
  1. `POST https://plex.tv/api/v2/pins` returns a code.
  2. The owner types the code at `plex.tv/link`.
  3. Gatefold polls the pin until the pin contains an auth token.
  4. `GET plex.tv/api/v2/resources` lists the servers.
  5. The owner selects a server and a connection URL. A local URL is better.
- `GET {server}/status/sessions` lists the active sessions. Each session has
  `User`, `Player` (`state` = playing, paused or buffering) and the metadata of
  the item. Keep only the sessions of the linked user.
- **Limit (to check):** `/status/sessions` possibly needs the token of the
  server owner (admin). Shared or managed users may not see the sessions. In
  that case, the owner links Gatefold once as admin. Then the owner selects the
  Plex users that this account follows.
- **Art:**
  - music: `thumb` (album)
  - movie: `thumb` (poster)
  - episode: `grandparentThumb` (series poster)
  - backdrop: `art`

  Fetch each image through `/photo/:/transcode?width=…&height=…&url=…`. Then
  the server makes the image smaller before it sends the image.
- **Up next:** none. Gatefold does not read Plex play queues (decision
  2026-12-19). Not all clients use one.

## Last.fm and ListenBrainz (bridges)

*Status 2026-12-19: done (`lastfm.rs`, `listenbrainz.rs`).*

- **Last.fm:** call `user.getRecentTracks&user=…&limit=1`.
  - During playback, the first track has `@attr.nowplaying="true"`.
  - Last.fm removes the flag when the track should end.
  - Each request needs an API key. A release build can include a key
    (`GATEFOLD_LASTFM_API_KEY` at build time). Without it, the owner makes a
    free key and pastes it in the login.
  - Errors come as JSON (`{"error": 10, "message": …}`), also with HTTP 400
    and 403. Gatefold reads the code: 10 and 26 (bad key) and 17 (hidden
    recent listening) need a new login. 29 is the rate limit.
  - Gatefold asks for the image at 770 px (`/770x0/` in the address). If
    that fails, it uses the 300 px image.
  - The art URLs are frequently a placeholder star image. In that case, use
    the typeset cover (the title on a field of colour).
- **ListenBrainz:** `playing-now` needs no auth for public profiles.
  - An unknown user gives HTTP 404.
  - The limit is 30 requests in 10 seconds (`X-RateLimit-*` headers).
    ListenBrainz asks for a contact address in the user agent. Gatefold
    sends the project page.
  - For the art, Gatefold uses `mbid_mapping.caa_release_mbid`, then
    `additional_info.release_mbid`. It reads the Cover Art Archive
    `front-1200` image, then `front-500`. The archive redirects to
    archive.org.
- Neither service gives the pause state or up next.

## Services without a native API (at 2026-12-18)

- **TIDAL:** the developer API (openapi.tidal.com/v2) covers the catalogue,
  collections and playlists. It gives no playback state. The community request
  for "now playing" is still open.
- **YouTube Music:** there is no official API. Unofficial libraries read the
  history, not the live playback, and they stop working frequently. They are
  not reliable enough for Gatefold.
- **Amazon Music:** the Web API is a closed beta. It includes a v2 "current
  entity in queue" endpoint. Amazon Music must approve each security profile.
  Do this research again if Amazon opens the API.
- **Apple Music:** MusicKit gives the recently played items, but not the live
  playback. A bridge is possible later.

## Cover-art chain (maybe later)

This feature is not planned (decision 2026-12-19). When a source gives no
usable art (bridges, or small images), Gatefold tries
these sources in this order:

1. The image URL from the source, if the image is 500 px or larger.
2. A MusicBrainz release search (artist + album), then the Cover Art Archive
   `front-1200` image.
3. The iTunes Search API. Change `artworkUrl100` to 1200 × 1200.
4. A generated card that shows the artist and the title in large text.

Gatefold keeps art in a disk cache, with the key `artist|album`. The cache
removes the least recently used images when it is larger than approximately
200 MB.

## Sources

- Spotify:
  - [February 2026 developer access update](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security)
  - [Migration guide](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide)
  - [July 2026 quota update](https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates)
  - [Redirect URI rules](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri)
  - [December 2026 updates](https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers)
  - [December 2026 changelog](https://developer.spotify.com/personal/documentation/web-api/references/changes/december-2026)
  - [Access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers)
  - [Quotas and rate limits](https://developer.spotify.com/documentation/web-api/concepts/rate-limits)
- TIDAL: [community request for now playing](https://github.com/orgs/tidal-music/discussions/10)
- Amazon Music:
  - [Web API overview](https://developer.amazon.com/docs/music/API_web_overview.html)
  - [Playback overview](https://developer.amazon.com/docs/music/API_playback_overview.html)

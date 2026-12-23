# JSON API reference

The web UI uses this API. A script can use the same API with a token. All
paths start with `/api/v1`. The request bodies and the responses are JSON,
except where the table shows a different type.

> **Security:** the service listens on the local network (`0.0.0.0:8080`).
> The connection is plain HTTP. Use Gatefold only on a network that you
> trust.

## Authentication

The API accepts two types of credential:

- **A session cookie.** The web UI gets this cookie when the owner logs in.
- **An API token.** A script sends the token in the `Authorization` header.

To make a token, open **Settings → API tokens** in the web UI. Each token
starts with `gft_`. Gatefold shows the token one time only, and keeps only
a SHA-256 hash of it. Gatefold accepts 20 tokens at most.

```sh
export GATEFOLD_TOKEN=gft_...
curl -H "Authorization: Bearer $GATEFOLD_TOKEN" http://gatefold.local:8080/api/v1/state
```

A token can use all the routes in [Routes](#routes), except the routes
marked "Session only". A password change does not revoke the tokens. To
stop a script, revoke its token.

To use a session cookie with `curl`, log in and keep the cookie in a file:

```sh
curl -c jar -H 'content-type: application/json' \
    -d '{"password": "your password"}' http://127.0.0.1:8080/api/v1/auth/login
```

Then add `-b jar` to each command.

Gatefold refuses a change (`POST`, `PATCH`, `PUT` or `DELETE`) from a
different site with status 403. A script that sends no `Origin` header is
not from a different site.

## Examples

Upload photos (JPEG, PNG, WebP or HEIC, 50 MB at most for each file):

```sh
curl -F file=@beach.jpg -F file=@garden.png http://127.0.0.1:8080/api/v1/photos
```

Read the state (the photo on the panel, the last refresh, the time to the
next photo):

```sh
curl http://127.0.0.1:8080/api/v1/state
```

Show the next photo now:

```sh
curl -X POST http://127.0.0.1:8080/api/v1/actions/next-photo
```

Change settings. Send only the values that you change:

```sh
curl -X PATCH -H 'content-type: application/json' \
    -d '{"orientation": "portrait", "slideshow": {"interval_minutes": 30}}' \
    http://127.0.0.1:8080/api/v1/settings
```

Set the focus point of a photo for the landscape crop (0 to 1 on each
axis). Then disable the photo:

```sh
curl -X PATCH -H 'content-type: application/json' \
    -d '{"focus": {"landscape": [0.5, 0.3]}}' \
    http://127.0.0.1:8080/api/v1/photos/<id>
curl -X PATCH -H 'content-type: application/json' \
    -d '{"enabled": false}' http://127.0.0.1:8080/api/v1/photos/<id>
```

Delete a photo:

```sh
curl -X DELETE http://127.0.0.1:8080/api/v1/photos/<id>
```

Do the action of button B, as if a person pushed it:

```sh
curl -X POST http://127.0.0.1:8080/api/v1/actions/button/b
```

## Routes

### State and settings

| Method and path | Purpose |
|---|---|
| `GET /api/v1/state` | Panel, orientation, photo on the panel, last refresh, photo counts, quiet state, last button push. `panel` has the model, the size, the number of inks (`colours`), `small`, the four layout lists and `refresh_times`. `small` is `true` for a panel of 7.3" or less: each layout has an arrangement for the size. From 1.6.0, a small panel has each layout, so each list has all the values. `music_layouts` has the values of the `layout` setting that the panel has. `video_layouts`, `audiobook_layouts` and `podcast_layouts` do the same for the layout settings of films and TV, audiobooks and podcasts. The panel shows Standard for a value that is not in its list. `refresh_times` has one entry for each speed of the panel |
| `GET /api/v1/events` | Server-sent events. Gatefold sends a `change` event after each change. Then read the state again |
| `GET /api/v1/settings` | All settings |
| `PATCH /api/v1/settings` | Change settings. Send a partial JSON object |
| `GET /api/v1/time-zones` | The time zones for quiet hours |

### Updates

| Method and path | Purpose |
|---|---|
| `GET /api/v1/update` | The installed version, the available release and its notes, the last check, the current task and the result of the last install. `/api/v1/state` contains the same object as `update` |
| `POST /api/v1/update/check` | Ask GitHub for the latest release. The response comes after the check |
| `POST /api/v1/update/install` | Session only. Body: `{"version": "X.Y.Z"}`. The version must be the available release. The answer is `202`, and the download continues. The answer is `409` if the frame cannot install updates, or if a check or an install runs |

Read [Updates from the web UI](updates.md) for the install steps.

### Photos

| Method and path | Purpose |
|---|---|
| `GET /api/v1/photos` | All photos, in upload order |
| `POST /api/v1/photos` | Upload photos (`multipart/form-data`, fields named `file`) |
| `GET /api/v1/photos/{id}` | One photo |
| `PATCH /api/v1/photos/{id}` | Change `enabled`, `name`, `focus` or `dither` |
| `DELETE /api/v1/photos/{id}` | Delete a photo |
| `POST /api/v1/photos/{id}/show` | Show this photo at the next refresh |
| `GET /api/v1/photos/{id}/thumb.png` | Preview. Add `?orientation=portrait` for the other orientation |
| `GET /api/v1/photos/{id}/source.jpg` | The photo for the crop editor |
| `GET /api/v1/preview/current.png` | The frame on the panel, in the palette colours |

An upload has a limit of 50 MB for each file. A request has no limit, so
one request can have many files. The web UI sends each file in its own
request.

The answer to an upload is a list with one photo for each file. The status
is `201`. Each photo has a `duplicate` field. If a file is already in the
crate, the upload adds nothing for that file: the list has the photo in
the crate, with `duplicate: true`. If all the files are already in the
crate, the status is `200`. Gatefold compares the SHA-256 of the files. A
photo has this value in its `sha256` field.

Thus a request that the browser sends two times does not make copies. A
browser can send a request again by itself when it does not get the
answer.

### Actions

| Method and path | Purpose |
|---|---|
| `POST /api/v1/actions/next-photo` | Show the next photo now |
| `POST /api/v1/actions/button/{a,b,c,d}` | Do the action of this button, as if a person pushed it |

### Accounts

| Method and path | Purpose |
|---|---|
| `GET /api/v1/accounts` | The linked accounts, in priority order, with what each account plays |
| `PUT /api/v1/accounts/order` | Set the priority order |
| `POST /api/v1/accounts/link` | Start a login flow: `{"provider": "jellyfin"}`. Add `"replace": "<id>"` to link an account again |
| `POST /api/v1/accounts/link/{flow}` | Send the next step of a login flow |
| `DELETE /api/v1/accounts/link/{flow}` | Cancel a login flow |
| `PATCH /api/v1/accounts/{id}` | Change `label` or `enabled` |
| `DELETE /api/v1/accounts/{id}` | Unlink an account |
| `GET /api/v1/accounts/{id}/art` | The art of the item that the account plays |

### Login and tokens

| Method and path | Purpose |
|---|---|
| `GET /api/v1/auth` | The login state. No credential is necessary |
| `POST /api/v1/auth/setup` | Set the first password with the setup code: `{"code": "...", "password": "..."}` |
| `POST /api/v1/auth/login` | Log in: `{"password": "..."}`. The response sets the session cookie |
| `POST /api/v1/auth/password` | Change the password. Session only |
| `POST /api/v1/auth/logout` | Log out this session. Session only |
| `GET /api/v1/tokens` | The API tokens, without their secrets. Session only |
| `POST /api/v1/tokens` | Make a token: `{"name": "..."}`. The response has the secret. Session only |
| `DELETE /api/v1/tokens/{id}` | Revoke a token. Session only |

## Settings

| Setting | Values | Default |
|---|---|---|
| `orientation` | `landscape`, `portrait` | `landscape` |
| `slideshow.interval_minutes` | 2 to 1440 | 15 |
| `slideshow.order` | `shuffle`, `upload` | `shuffle` |
| `slideshow.fit` | `fill` (crop around the focus point), `fit` (borders) | `fill` |
| `slideshow.border` | sRGB colour for `fit`, for example `[255, 255, 255]` | white |
| `refresh.photos` | `normal`, `medium`, `fast` | `normal` |
| `refresh.now_playing` | `normal`, `medium`, `fast`: for music | `fast` |
| `refresh.spoken` | `normal`, `medium`, `fast`: for audiobooks and podcasts | `normal` |
| `refresh.video` | `normal`, `medium`, `fast`: for films and TV | `normal` |
| `layout` | `tour-bill`, `centre-label`, `riso-print`, `standard`, `cassette`, `mixtape`, `tape-deck` | `tour-bill` |
| `dither` | `auto`, `pimoroni`, `gatefold` | `auto` |
| `now_playing.anticipate` | `true`, `false`: start the refresh of the next track before the current track ends | `true` |
| `now_playing.audiobook` | `listing`, `shelf`, `library`, `paperback`, `open-book`, `standard`, `riso-print`: the layout for audiobooks | `listing` |
| `now_playing.podcast` | `ticket`, `listing`, `on-air`, `archive-tape`, `standard`, `riso-print`: the layout for podcast episodes | `ticket` |
| `now_playing.album_mode` | `true`, `false`: show the album, not each track, while an album plays | `false` |
| `now_playing.series_mode` | `true`, `false`: show the series and the season, not each TV episode | `false` |
| `now_playing.video` | `tube`, `one-sheet`, `rental`, `standard`, `riso-print`: the layout for films. The old value `pick` is the same as `tube` | `tube` |
| `now_playing.tv` | `tube`, `one-sheet`, `rental`, `standard`, `riso-print`: the layout for TV episodes. Settings from before 1.5.0 do not have it. Then it has the value of `now_playing.video` | `tube` |
| `buttons.a` to `buttons.d` | `none`, `play_pause`, `next`, `previous`, `show_photos`, `next_layout`, `refresh`, `quiet_start`, `quiet_stop`, `orientation`, `show_address` | `none` |
| `quiet.enabled` | `true`, `false`: use quiet hours | `false` |
| `quiet.start` | A time as `HH:MM`, 24-hour | `23:00` |
| `quiet.end` | A time as `HH:MM`. An end before the start is on the next day | `07:00` |
| `quiet.now_playing` | `true`, `false`: also hold now playing during quiet hours | `false` |
| `quiet.time_zone` | An IANA time zone, for example `Europe/Dublin`. Empty: the time zone of the system | empty |

A change to `fit`, `border` or `dither` processes all photos again.

During quiet hours, the slideshow stops. If `quiet.now_playing` is `true`,
now playing also stops. The picture on the panel does not change. A photo
that the owner selects (`POST /api/v1/photos/{id}/show` or
`POST /api/v1/actions/next-photo`) still shows. `GET /api/v1/state` gives
`quiet`: `off`, `photos` (the slideshow stops) or `all` (no refreshes).

With `auto`, Gatefold measures how colourful each photo is. A muted photo
gets the Gatefold method. A colourful photo gets the Pimoroni method, with
lighter shadows. Read [render.md](render.md). To set the method for one
photo, send `{"dither": "gatefold"}` to `PATCH /api/v1/photos/{id}`. The
values are `auto`, `pimoroni`, `gatefold`, or `null` for the setting.

# Run Gatefold as a service

`gatefold serve` runs the slideshow and the web API. The web UI comes in a
later step. This guide tells you how to install the service on the Pi and how
to use the API.

> **Security:** the service listens on the local network (`0.0.0.0:8080`).
> The web UI and the API need the owner password. The connection is plain
> HTTP, so use Gatefold on a network that you trust only.

## 1. Install on the Pi

Prepare the Pi first. Read [pi-setup.md](pi-setup.md). Then build the
binary. Read [panel-test.md](panel-test.md), step 1.

1. Copy the binary, the unit and the install script to the Pi:

   ```sh
   scp target/aarch64-unknown-linux-gnu/release/gatefold \
       deploy/gatefold.service scripts/install-pi.sh gatefold.local:
   ```

2. On the Pi, run the install script:

   ```sh
   sudo sh install-pi.sh ./gatefold ./gatefold.service
   ```

   The script does these steps:

   - It makes the `gatefold` system user and adds it to the `spi`, `i2c` and
     `gpio` groups.
   - It installs the binary as `/usr/local/bin/gatefold`.
   - It installs and starts `gatefold.service`.

3. Read the log:

   ```sh
   journalctl -u gatefold -f
   ```

   The log shows the detected panel and `listening on http://0.0.0.0:8080`.

To update, run the same steps with the new binary. The service waits for a
refresh in progress before it stops. This can take up to 65 s.

## 2. Data

Gatefold keeps all data in `/var/lib/gatefold`:

| Path | Content |
|---|---|
| `config.json` | Settings |
| `photos/<id>/original` | The uploaded file, unchanged |
| `photos/<id>/meta.json` | Name, upload time, enabled, focus points, status |
| `photos/<id>/frame-l.gfb`, `frame-p.gfb` | The panel frames for landscape and portrait |
| `photos/<id>/thumb-l.png`, `thumb-p.png` | 320 px previews |

When the panel profile or its palette changes, Gatefold processes the photos
again at the next start.

## 3. Set the owner password

Before the first login, Gatefold writes a six-digit setup code to its log:

```sh
journalctl -u gatefold | grep "setup code"
```

1. Open `http://gatefold.local:8080` on your phone or computer.
2. Enter the setup code and a password with 8 or more characters.

The setup code changes at each start until a password is set. To change the
password later, use Settings in the web UI.

## 4. API examples

A script uses an API token:

1. In the web UI, open **Settings**, then **API tokens**.
2. Type a name for the script, then select **Make a token**.
3. Copy the token. Gatefold shows it one time only, and keeps only a hash of
   it.

Each token starts with `gft_`. Keep it secret, as you keep a password. Send
it in the `Authorization` header:

```sh
export GATEFOLD_TOKEN=gft_...
curl -H "Authorization: Bearer $GATEFOLD_TOKEN" http://gatefold.local:8080/api/v1/state
```

A token can use all the API in the table below. It cannot change the
password, and it cannot make, list or revoke tokens. A password change does
not revoke the tokens. To stop a script, revoke its token in **Settings**.
Gatefold accepts 20 tokens at most.

The examples below use `curl` on the Pi with a session cookie, as the web UI
does. First, log in and keep the session cookie in a file:

```sh
curl -c jar -H 'content-type: application/json' \
    -d '{"password": "your password"}' http://127.0.0.1:8080/api/v1/auth/login
```

Then add `-b jar` (or the `Authorization` header) to each command below.

Upload photos (JPEG, PNG, WebP or HEIC, 50 MB at most for each file):

```sh
curl -F file=@beach.jpg -F file=@garden.png http://127.0.0.1:8080/api/v1/photos
```

Read the state (the photo on the panel, the last refresh, the time to the next
photo):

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

Set the focus point of a photo for the landscape crop (0 to 1 on each axis),
or disable the photo:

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

| Method and path | Purpose |
|---|---|
| `GET /api/v1/state` | Panel, orientation, photo on the panel, last refresh, photo counts |
| `GET /api/v1/settings` | All settings |
| `PATCH /api/v1/settings` | Change settings (a partial JSON object) |
| `GET /api/v1/photos` | All photos, in upload order |
| `POST /api/v1/photos` | Upload (`multipart/form-data`, fields named `file`) |
| `GET /api/v1/photos/{id}` | One photo |
| `PATCH /api/v1/photos/{id}` | `enabled`, `name`, `focus`, `dither` |
| `DELETE /api/v1/photos/{id}` | Delete a photo |
| `GET /api/v1/photos/{id}/thumb.png` | Preview. Add `?orientation=portrait` for the other orientation |
| `GET /api/v1/preview/current.png` | The frame on the panel, in the palette colours |
| `POST /api/v1/actions/next-photo` | Show the next photo now |
| `POST /api/v1/actions/button/{a,b,c,d}` | Do the action of this button, as if you pushed it |
| `GET /api/v1/time-zones` | The time zones for quiet hours |
| `GET /api/v1/tokens` | The API tokens, without their secrets. Session only |
| `POST /api/v1/tokens` | Make a token: `{"name": "..."}`. The response has the secret. Session only |
| `DELETE /api/v1/tokens/{id}` | Revoke a token. Session only |

## 5. Settings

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
| `layout` | `tour-bill`, `centre-label`, `riso-print`, `standard` | `tour-bill` |
| `dither` | `auto`, `pimoroni`, `gatefold` | `auto` |
| `now_playing.anticipate` | `true`, `false`: start the refresh of the next track before the current track ends | `true` |
| `now_playing.audiobook` | `listing`, `shelf`: the layout for audiobooks | `listing` |
| `now_playing.podcast` | `ticket`, `listing`: the layout for podcast episodes | `ticket` |
| `now_playing.album_mode` | `true`, `false`: show the album, not each track, while an album plays | `false` |
| `now_playing.series_mode` | `true`, `false`: show the series and the season, not each TV episode | `false` |
| `now_playing.video` | `pick`, `one-sheet`, `rental`: the layout for films and TV episodes | `pick` |
| `buttons.a` to `buttons.d` | `none`, `next`, `previous`, `show_photos`, `next_layout`, `refresh`, `quiet_start`, `quiet_stop`, `orientation`, `show_address` | `none` |
| `quiet.enabled` | `true`, `false`: use quiet hours | `false` |
| `quiet.start` | A time as `HH:MM`, 24-hour | `23:00` |
| `quiet.end` | A time as `HH:MM`. An end before the start is on the next day | `07:00` |
| `quiet.now_playing` | `true`, `false`: also hold now playing during quiet hours | `false` |
| `quiet.time_zone` | An IANA time zone, for example `Europe/Dublin`. Empty: the time zone of the system | empty |

A change to `fit`, `border` or `dither` processes all photos again.

During quiet hours, the slideshow stops. If `quiet.now_playing` is `true`,
now playing also stops. The picture on the panel does not change. A photo
that you select (`POST /api/v1/photos/{id}/show` or `POST /api/v1/actions/next-photo`)
still shows. `GET /api/v1/state` gives `quiet`: `off`, `photos` (the
slideshow stops) or `all` (no refreshes). `GET /api/v1/time-zones` gives the
time zones of the system.

With `auto`, Gatefold measures how colourful each photo is. A muted photo
gets the Gatefold method. A colourful photo gets the Pimoroni method, with
lighter shadows. Read `docs/design/render.md`. To set the method for one
photo, send `{"dither": "gatefold"}` (or `auto`, `pimoroni`, or `null` for
the setting) to `PATCH /api/v1/photos/{id}`.

## 6. Run on a desktop computer

Use the simulator. Gatefold writes each frame to a PNG file:

```sh
cargo run -p gatefold -- serve --data /tmp/gatefold --simulator /tmp/panel.png
```

Add `--realistic-timing` to wait for the real refresh times of the panel.

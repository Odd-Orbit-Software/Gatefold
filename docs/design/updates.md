# Updates from the web UI

Gatefold can install a new release when the owner taps **Install** in
**Settings**. This page tells how the service finds a release, how it
checks the release, and how the helper installs it.

The code is in `crates/gatefold/src/update.rs`. The units are in
`deploy/gatefold-update.path` and `deploy/gatefold-update.service`.

## Two parts

`gatefold.service` runs as the user `gatefold`, with
`ProtectSystem=strict`. It cannot write `/usr/local/bin`. Thus the update
has two parts:

| Part | Runs as | Does |
|---|---|---|
| The service | `gatefold` | Finds the release, downloads it, checks it and puts it in `/var/lib/gatefold/update/staged`. Then it writes `update/request.json` |
| The helper, `gatefold update apply` | root | Checks the staged release again, installs the binary, restarts the service and checks its health. If the health check fails, it puts back the old binary and the old settings |

`gatefold-update.path` watches for `update/request.json`. When the file
is there, systemd starts `gatefold-update.service`, a `oneshot` unit that
runs the helper.

The service does not trust the helper to do the checks, and the helper
does not trust the service. Each part checks the signature with the
public key in its own binary.

## Find a release

The service sends a request to
`https://api.github.com/repos/Odd-Orbit-Software/Gatefold/releases/latest`.
It does this 90 seconds after a start, then each 24 hours. **Check now**
sends the same request.

- The service ignores drafts and prereleases.
- The tag must be `vX.Y.Z`. Gatefold compares the three numbers.
- The service shows a release only if its version is higher than the
  installed version.
- The service keeps the first 16 KiB of the release notes. The web UI
  shows them as text. No HTML from the notes goes into the page.
- The link to the release page is always the GitHub page for the tag.
  The service does not use the link in the answer.

The service runs the check only if `/etc/systemd/system/gatefold-update.path`
is on the Pi. A computer does not check.

## Check a release

The service downloads `gatefold-aarch64`, `BUILD.json`, `SHA256SUMS` and
`SHA256SUMS.sig` into `update/download`. It does these checks in this
sequence:

1. The Ed25519 signature in `SHA256SUMS.sig` is correct for
   `SHA256SUMS`. The public key is `deploy/release-key.pub`, which the
   build puts in the binary.
2. The SHA-256 hashes of `BUILD.json` and `gatefold-aarch64` agree with
   `SHA256SUMS`.
3. `BUILD.json` has the version of the release, the tag `vX.Y.Z` and the
   platform `aarch64-unknown-linux-gnu`.
4. The binary is an ARM64 ELF file of less than 64 MiB.

If a check fails, the service deletes the download and shows the error.
If all checks pass, it renames `update/download` to `update/staged`. Then
it writes `update/request.json` with the version.

## Install a release

The helper does these steps:

1. It renames `request.json`, so that the path unit does not start again.
2. It copies the staged files to `/usr/local/lib/gatefold/incoming`. Only
   root can write this folder. It does all the checks again on this copy.
3. It refuses a version that is not higher than the installed version.
4. It copies the installed binary to
   `/usr/local/lib/gatefold/gatefold.previous`. It copies the settings,
   the accounts, the login data and the keys to `update/backup`.
5. It writes `update/status.json` with the phase `installing`.
6. It replaces `/usr/local/bin/gatefold` in one rename, and restarts
   `gatefold.service`.
7. It checks the health of the new version. `GET /api/v1/auth` must give
   `200` two times, 10 seconds apart, and the service must be active. The
   limit is 180 seconds.
8. It writes `status.json` with the result.

| Phase | Meaning |
|---|---|
| `installing` | The helper runs |
| `installed` | The new version is healthy |
| `rolled_back` | The new version failed. The helper put back the old binary and the old settings, and the old version runs |
| `failed` | The rollback also failed. Connect with SSH and read [Troubleshooting](../usage/troubleshooting.md#an-update-did-not-install) |

The helper gives the files that it writes in `/var/lib/gatefold` to the
owner of that folder.

The photos stay in `/var/lib/gatefold` during the update. The helper does
not copy them.

## The web UI

The update state is in `/api/v1/update` and in the `update` field of
`/api/v1/state`. Read [the API reference](api.md#updates). The service
sends a `change` event when the state changes.

- While the helper runs, the web UI cannot connect. It tries again.
- When it connects, it compares the version with the version that it
  had. If the version is different, the page loads again, so that the
  browser gets the new web UI.
- If the helper does not start in 5 minutes, the service stops the wait
  and shows an error. This occurs on a frame that does not have the
  helper units.

The panel shows no message during an update. The picture stays on the
panel while the service restarts. After the restart, the service draws the
panel again only if the scene changed. Two files in `/var/lib/gatefold`
make this possible:

| File | Content |
|---|---|
| `current-photo` | The ID of the photo on the panel. After a start, the slideshow shows this photo first |
| `panel-frame` | The hash of the frame on the panel. If the first frame after a start has the same hash, the panel worker does not refresh |

`gatefold panel` and `gatefold photo show` delete `panel-frame`, because
they change the panel. A new Rust version can change the hash. Then the
first start after the update draws the panel one time.

The helper writes one line for each step to the journal of
`gatefold-update.service`.

## Limits

- The first update from 1.0.0 is by hand, because 1.0.0 has no helper.
- The helper uses `/usr/local/lib/gatefold`, so the unit has
  `ReadWritePaths=/usr/local/bin /usr/local/lib/gatefold /var/lib/gatefold`.
- The health URL in `gatefold-update.service` must agree with `--listen`
  in `gatefold.service`.
- The service keeps one release on the SD card at a time. The download is
  approximately 10 MB.

## Test on a computer

`cargo test -p gatefold update` tests the checks, the install and the
rollback with a test key and a test system.

To see the web UI flow on a computer, run a debug build with
`GATEFOLD_DEV_UPDATES=1`. The service then shows **Install**. The helper
does not run, so the install stops at the restart step.

To download and check a release with no install, run:

```sh
gatefold update fetch 1.1.0 --dir /tmp/gatefold-fetch
```

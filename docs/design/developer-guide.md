# Developer guide

This guide tells you about the crates of Gatefold, how to build and test
them, and how to run a development build on a Pi. For the release process, read
[releases.md](releases.md).

## Rules for all changes

- The Pi Zero 2 W has 512 MB of memory. Keep one full-size image in memory
  at a time, at most.
- Keep secrets out of the log. Show a secret in the web UI only with a mask.
- The panel shows the name of a service. It never shows the name of an
  account.
- Use synthetic data for tests and screenshots. Do not use real photos or
  real account data.
- Write the documentation in ASD-STE100. The user guides in `docs/usage`
  use a softer form of it.
- Report the desktop checks and the Pi checks separately.

## Crates

| Crate | Purpose |
|---|---|
| `gatefold-core` | The Director: a pure state machine. It receives events and the time, and it returns effects. It does no I/O and reads no clock |
| `gatefold-panel` | The panel hardware: the EEPROM, the panel profiles, the EL133UF1 driver, the buttons, the frame format (`.gfb`) and the PNG simulator |
| `gatefold-render` | The photo pipeline (decode, fit, tone, dither) and the layouts for now playing, audiobooks, podcasts, films, TV and the address screen |
| `gatefold-providers` | One module for each music or video service. Each module has a login flow, a poll and, if the service permits it, player control |
| `gatefold` | The binary: the HTTP server, the store, the accounts, the photo library and the command-line tools |

The web UI is in `web/`. It is TypeScript with no framework. The build
writes `web/dist`, and the binary embeds `web/dist`. Thus you must commit
`web/dist` after each change to `web/src`.

For the design of the panel driver, read [panel.md](panel.md). For the
image pipeline and the layouts, read [render.md](render.md).

## Data directory

Gatefold keeps all data in one directory. On the Pi, this is
`/var/lib/gatefold`.

| Path | Content |
|---|---|
| `config.json` | Settings |
| `auth.json` | The password hash (Argon2id) |
| `sessions.json`, `tokens.json` | The SHA-256 hashes of the login sessions and the API tokens |
| `accounts.json` | The linked accounts and their order |
| `secrets.bin`, `key.bin` | The tokens and passwords of the accounts, and the key that encrypts them |
| `photos/<id>/original` | The uploaded file, with no change |
| `photos/<id>/meta.json` | Name, upload time, enabled, focus points, status |
| `photos/<id>/frame-l.gfb`, `frame-p.gfb` | The panel frames for landscape and portrait |
| `photos/<id>/thumb-l.png`, `thumb-p.png` | 320 px previews |

When the panel profile or its palette changes, Gatefold processes the
photos again at the next start.

## Build and run on a desktop computer

You need Rust 1.96, Node.js and pnpm 11.5.

1. Build the web UI:

   ```sh
   pnpm --dir web install --frozen-lockfile
   pnpm --dir web build
   ```

2. Run the service with the simulator. Gatefold writes each frame to a PNG
   file:

   ```sh
   cargo run -p gatefold -- serve --data /tmp/gatefold --simulator /tmp/panel.png
   ```

3. Open `http://127.0.0.1:8080`. The setup code is in the terminal.

Add `--realistic-timing` to wait for the real refresh times of the panel.

To show a test pattern or one photo without the service:

```sh
cargo run -p gatefold -- panel test --pattern bands --simulator /tmp/panel.png
cargo run -p gatefold -- photo show beach.jpg --simulator /tmp/panel.png
```

## Desktop checks

```sh
sh scripts/check.sh
```

This command runs `cargo fmt --check`, clippy with `-D warnings` and all
tests. If `web/node_modules` exists, it also builds the web UI and checks
that the commit has the current `web/dist`. These checks do not use a Pi or a panel. CI
runs the same checks. Read [releases.md](releases.md).

## Build for the Pi

The Pi binary is for `aarch64-unknown-linux-gnu` with glibc 2.41 (Debian 13
"trixie"). On an x86 computer, use Zig 0.15 as the linker.

1. Add the target:

   ```sh
   rustup target add aarch64-unknown-linux-gnu
   ```

2. Build. Set `GATEFOLD_ZIG` to the Zig binary, or put `zig` on `PATH`:

   ```sh
   GATEFOLD_ZIG=/path/to/zig sh scripts/build-pi.sh
   ```

   The binary is `target/aarch64-unknown-linux-gnu/release/gatefold`.

3. Copy the binary, the unit and the install script to the Pi. Then install:

   ```sh
   scp target/aarch64-unknown-linux-gnu/release/gatefold \
       deploy/gatefold.service deploy/gatefold-update.service \
       deploy/gatefold-update.path scripts/install-pi.sh gatefold.local:
   ssh gatefold.local sudo sh install-pi.sh ./gatefold ./gatefold.service
   ```

On an ARM64 Linux computer, build natively. Set the linker to `cc`, because
`.cargo/config.toml` sets the Zig linker for this target:

```sh
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=cc cargo build --locked --release -p gatefold
```

## Pi checks

Do these checks on a Pi with the panel after a change to the panel, the
buttons or the service:

1. Read the EEPROM: `gatefold panel info`.
2. Stop the service. Show the test pattern:
   `gatefold panel test --pattern bands --speed fast`.
   The command prints the time of each step.
3. Start the service. Read the log: `journalctl -u gatefold -f`.

The refresh time depends on the idle time before the refresh. A refresh
after 40 s or more of idle time is slower. Read [panel.md](panel.md).

To compare with the Pimoroni Python library, install it in a separate
environment:

```sh
sudo apt install -y python3-dev
python3 -m venv ~/gatefold-ref/venv
~/gatefold-ref/venv/bin/pip install inky
~/gatefold-ref/venv/bin/python -c "from inky.eeprom import read_eeprom; print(read_eeprom())"
```

The result must show `display_variant` 21 or 27, and 1600 × 1200.

## Add a music or video service

A new service is one module in `gatefold-providers`. It needs no web UI
code. The module gives these parts:

- A login flow. The web UI shows each step of the flow in one standard
  form.
- A client that reads the playback (`Client::poll`) and the next item
  (`Client::up_next`).
- An art fetch (`Client::art`). The art goes through Gatefold, because the
  art addresses of self-hosted servers contain credentials.
- Optional: player control (`Client::control`). Return
  `ControlResult::Unsupported` if the service has no remote control.

Add a variant for the service to `ProviderKind`, `LinkFlow` and `Client`.
Add tests with recorded, synthetic responses. The clients change API
responses into Gatefold types only. The account supervisor in the
`gatefold` crate owns the poll timers, the retries and the storage of
secrets.

The planned services are in
[the possible features list](https://github.com/Odd-Orbit-Software/Gatefold/blob/main/docs/planning/possible-features.md).

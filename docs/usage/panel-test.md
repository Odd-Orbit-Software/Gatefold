# Build Gatefold and test the panel

Gatefold does not have a `serve` command yet. This guide tells you how to
build the binary for the Pi and test the panel with it.

Prepare the Pi first. Read [pi-setup.md](pi-setup.md).

## 1. Build on a desktop computer

You need Rust 1.96 and Zig 0.15.

1. Add the target:

   ```sh
   rustup target add aarch64-unknown-linux-gnu
   ```

2. Build. Set `GATEFOLD_ZIG` to the Zig binary, or put `zig` on `PATH`:

   ```sh
   GATEFOLD_ZIG=/path/to/zig sh scripts/build-pi.sh
   ```

   The binary is `target/aarch64-unknown-linux-gnu/release/gatefold`.

3. Copy the binary to the Pi:

   ```sh
   scp target/aarch64-unknown-linux-gnu/release/gatefold gatefold.local:
   ```

## 2. Read the panel EEPROM

On the Pi, run:

```sh
./gatefold panel info
```

For the Inky Impression 13.3", the result shows `variant: 21` or
`variant: 27`, the profile name, the button pins and the refresh times.

If the command shows an I²C error, make sure that I²C is on. Read
[pi-setup.md](pi-setup.md).

## 3. Show a test pattern

```sh
./gatefold panel test --pattern bands --speed fast
```

- `--pattern`: `bands` (six colour bands), `reference` (the pattern of the
  driver test) or `white` (clears the panel).
- `--speed`: `normal`, `medium` or `fast`.

The command prints the times of each step. Example from 2026-12-19:

```
showing the bands pattern at fast speed
setup 0.33 s, transfer 0.78 s, refresh 7.81 s, total 9.27 s
```

The refresh time depends on the idle time before the refresh. A refresh after
40 s or more of idle time is slower. Read [../design/panel.md](../design/panel.md).

## 4. Test without a panel

On a desktop computer, write a PNG file instead:

```sh
cargo run -p gatefold -- panel test --pattern bands --simulator /tmp/panel.png
```

## 5. Desktop checks

```sh
sh scripts/check.sh
```

This command runs the format check, clippy and all tests. These checks do not
use a Pi or a panel.

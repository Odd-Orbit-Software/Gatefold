# Install Gatefold on a Raspberry Pi

This guide takes you from a blank SD card to a frame that shows your photos.
It takes about 20 minutes, most of it spent waiting for the Pi.

## What you need

- A Raspberry Pi Zero 2 W. We test Gatefold on this model only.
- A Pimoroni Inky Impression panel (the table below). The HAT sits on the
  GPIO header of the Pi.
- A microSD card of 8 GB or more, and a power supply for the Pi.
- A phone or computer on the same Wi-Fi network.

Gatefold needs Raspberry Pi OS based on Debian 13 ("trixie"), 64-bit. The
release binary does not run on older versions of Raspberry Pi OS.

### Panels

| Panel | Pixels | Inks | Refresh speeds | Tested on a panel |
|---|---|---|---|---|
| Inky Impression 13.3" | 1600 × 1200 | Spectra 6 | 3 | Yes |
| Inky Impression 5.7" | 600 × 448 | 7 colours | 1 | Yes |
| Inky Impression 7.3" (2025) | 800 × 480 | Spectra 6 | 3 | No |
| Inky Impression 7.3" (first model) | 800 × 480 | 7 colours | 1 | No |
| Inky Impression 4.0" (2025) | 600 × 400 | Spectra 6 | 3 | No |
| Inky Impression 4" (first model) | 640 × 400 | 7 colours | 1 | No |

- Gatefold reads the EEPROM of the HAT and selects the panel. You do not
  set the panel model.
- We have a 13.3" panel and a 5.7" panel. For the other panels, Gatefold
  sends the same data as the Pimoroni driver. Nobody saw the result on a
  panel, so problems are possible.
- The 13.3" panel has all the now-playing layouts. A smaller panel has
  four layouts for music: Tour Bill, Centre Label, Riso Print and
  Standard. It shows audiobooks, podcasts, films and TV in Standard.
- A refresh of the 5.7" panel takes about 40 seconds.

## 1. Write the SD card

1. Open Raspberry Pi Imager on your computer.
2. Select your Pi model and **Raspberry Pi OS Lite (64-bit)**.
3. In the settings of Imager, set these values:
   - The hostname: `gatefold`. The web UI is then at `gatefold.local`.
   - Your Wi-Fi network and its password.
   - A username and a password, and turn on SSH.
4. Write the card. Put it in the Pi, connect the panel and turn on the
   power.

The first start takes a few minutes. Then connect from your computer:

```sh
ssh gatefold.local
```

## 2. Turn on SPI and I²C

The panel uses SPI for the picture and I²C for its EEPROM. The EEPROM tells
Gatefold which panel is on the Pi. On the Pi, run:

```sh
sudo raspi-config nonint do_spi 0
sudo raspi-config nonint do_i2c 0
echo 'dtoverlay=spi0-0cs' | sudo tee -a /boot/firmware/config.txt
sudo reboot
```

The `spi0-0cs` line stops the kernel from using the chip-select pins.
Gatefold controls the chip selects of the panel itself: BCM 26 and BCM 16
on the 13.3" panel, and BCM 8 on a smaller panel.

## 3. Install the latest release

Connect to the Pi again, then download and unpack the latest release:

```sh
curl -LO https://github.com/Odd-Orbit-Software/Gatefold/releases/latest/download/gatefold-aarch64.tar.gz
tar -xzf gatefold-aarch64.tar.gz
cd gatefold
sudo sh install-pi.sh ./gatefold ./gatefold.service
```

The install script does these steps:

- It installs `heif-dec` for HEIC photos and the Noto CJK font for
  Japanese, Korean and Chinese titles.
- It makes a `gatefold` system user in the `spi`, `i2c` and `gpio` groups.
  Gatefold does not run as root.
- It installs the binary as `/usr/local/bin/gatefold`, and installs and
  starts `gatefold.service`.
- It installs the update helper, `gatefold-update.path` and
  `gatefold-update.service`. With the helper, you can install a new
  release from **Settings**.

All releases are on the
[releases page](https://github.com/Odd-Orbit-Software/Gatefold/releases).

### Check the download (optional)

Each release has a `SHA256SUMS` file with an Ed25519 signature. To check
that a download comes from Odd Orbit Software, run these commands in the
folder with the tarball:

```sh
base=https://github.com/Odd-Orbit-Software/Gatefold/releases/latest/download
curl -LO $base/SHA256SUMS -LO $base/SHA256SUMS.sig
curl -LO https://raw.githubusercontent.com/Odd-Orbit-Software/Gatefold/main/deploy/release-key.pub
openssl pkeyutl -verify -rawin -pubin -inkey release-key.pub -in SHA256SUMS -sigfile SHA256SUMS.sig
sha256sum --check --ignore-missing SHA256SUMS
```

The first check prints `Signature Verified Successfully`. The second
prints `gatefold-aarch64.tar.gz: OK`.

## 4. Set the password

Before the first login, Gatefold writes a six-digit setup code to its log.
Read it on the Pi:

```sh
journalctl -u gatefold | grep "setup code"
```

1. Open `http://gatefold.local:8080` on your phone or computer. If this
   address does not open, use the IP address of the Pi, for example
   `http://192.168.1.20:8080`.
2. Type the setup code and a password of 8 or more characters.

The setup code changes each time the service starts, until you set a
password. Everybody who uses the web UI needs this password.

The web UI uses plain HTTP on your local network. Use Gatefold only on a
network that you trust.

## 5. Add your first photos

Open **Photos**, tap **Add photos** and select some photos. The frame shows
the first one when it is ready. Read [Photos](photos.md) for crops and
colour. To show your music, read [Link your music and video](services.md).

## Update Gatefold

Gatefold looks for a new release once a day. When there is one, **Now**
and **Settings** tell you. Open **Settings**, read what is new under
**Updates**, and tap **Install**. Read [Settings](settings.md#updates) for
the details.

Gatefold 1.0.0 has no update helper. To get from 1.0.0 to a later
version, do step 3 again one time. After that, you can update from
**Settings**.

You can always update by hand: do step 3 again with the new release. Your
settings, photos and linked accounts stay in `/var/lib/gatefold`.

If the panel is in a refresh, the service waits for the refresh to end
before it stops. This can take up to 65 seconds.

To see the version that runs now, open **Settings** and read **About**.

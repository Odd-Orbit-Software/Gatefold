# Prepare the Raspberry Pi

We tested these steps on 2026-12-18 with this hardware and software:

- Raspberry Pi Zero 2 W
- Raspberry Pi OS (Debian 13 "trixie", 64-bit, kernel 6.18)
- Inky Impression 13.3" (Spectra 6)

## 1. Turn on SPI and I²C

1. Run these commands:

   ```sh
   sudo raspi-config nonint do_spi 0
   sudo raspi-config nonint do_i2c 0
   echo 'dtoverlay=spi0-0cs' | sudo tee -a /boot/firmware/config.txt
   ```

2. Restart the Pi:

   ```sh
   sudo reboot
   ```

What each setting does:

- SPI (`/dev/spidev0.0`) sends the image to the panel.
- Gatefold uses I²C (`/dev/i2c-1`) to read the EEPROM on the HAT. The EEPROM
  tells Gatefold which panel is on the Pi.
- `spi0-0cs` stops the kernel from using the chip-select pins. The panel
  driver controls the two chip selects of the 13.3" (BCM 26 and BCM 16) through
  GPIO.

The user that runs Gatefold must be in the `spi`, `i2c` and `gpio` groups.
On Raspberry Pi OS, the default user is in these groups. Gatefold does not
need root access to control the panel.

## 2. Check the panel (optional)

This check uses the Pimoroni Python library. Gatefold does not need Python.
Use this check only to find hardware problems.

1. Install the build files for Python. The `spidev` and `gpiod` packages
   compile from source and need them:

   ```sh
   sudo apt install -y python3-dev
   ```

2. Make a Python environment and install the Pimoroni library:

   ```sh
   python3 -m venv ~/gatefold-ref/venv
   ~/gatefold-ref/venv/bin/pip install inky
   ```

3. Read the EEPROM:

   ```sh
   ~/gatefold-ref/venv/bin/python -c "from inky.eeprom import read_eeprom; print(read_eeprom())"
   ```

4. Check that the result shows `display_variant` 21 or 27, and 1600 × 1200.
   These values identify a 13.3" Spectra 6 panel.

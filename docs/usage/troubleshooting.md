# Troubleshooting

Most problems show in the service log. Start there.

## Read the log

On the Pi, run:

```sh
journalctl -u gatefold -f
```

At each start, the log shows the panel that Gatefold found and
`listening on http://0.0.0.0:8080`. Each failed login step to a music or
video service also goes to the log. The log never shows passwords or
tokens.

To restart the service:

```sh
sudo systemctl restart gatefold
```

## The web UI does not open

- Use the IP address of the Pi in place of `gatefold.local`, for example
  `http://192.168.1.20:8080`. Some networks and phones do not resolve
  `.local` names.
- If you set buttons, push the button for **Show the web address and QR
  code**. The frame shows the address.
- Make sure that the phone is on the same network as the frame, and not on
  a guest network.
- Check that the service runs: `systemctl status gatefold`.

## The frame does not change

- A refresh takes 14 to 26 seconds. During a refresh, the panel flashes.
  This is normal for e-paper.
- Look at the **Now** screen. A **Quiet hours** row means that the
  slideshow stops until the time that it shows.
- If a service plays, the frame shows it and not the photos. Read
  [Now playing](now-playing.md).

## Check the panel

1. Read the EEPROM of the panel:

   ```sh
   gatefold panel info
   ```

   For the Inky Impression 13.3", the result shows `variant: 21` or
   `variant: 27`, the profile name, the button pins and the refresh
   times. If the command shows an I²C error, do step 2 of
   [the install guide](install-pi.md#2-turn-on-spi-and-i2c) again.

2. Stop the service, show a test pattern, then start the service again:

   ```sh
   sudo systemctl stop gatefold
   gatefold panel test --pattern bands --speed fast
   sudo systemctl start gatefold
   ```

   The panel shows six bands of colour. `--pattern white` clears the panel.

The user that runs these commands must be in the `spi`, `i2c` and `gpio`
groups. On Raspberry Pi OS, the default user is in these groups.

## Reset the password

If you forget the password, delete the password file and the login
sessions. Gatefold then asks for a new setup code, and all browsers must log
in again.

```sh
sudo systemctl stop gatefold
sudo rm -f /var/lib/gatefold/auth.json /var/lib/gatefold/sessions.json
sudo systemctl start gatefold
journalctl -u gatefold | grep "setup code"
```

Then open the web UI and set a new password with the new code. Your
photos, settings, linked accounts and API tokens stay.

## A photo shows "Cannot use this file"

Gatefold cannot read the file. Delete it, then upload a JPEG, PNG, WebP or
HEIC file. If a HEIC photo fails, run the install script again. The script
installs `heif-dec`, and this needs a network connection.

## A cover or a photo has a white area

The **Pimoroni** colour method shows a light pink, a magenta or a cyan area
as white on a panel with six inks. Open **Settings** and set the **Colour
method** to **Auto** or to **Gatefold**. For one photo, set the method on
the page of the photo. The panel has no magenta ink, so a pink area then
shows darker and more purple.

## A server works on my laptop but not on the frame

Your router can block DNS answers that point to local addresses. Read
[If the frame cannot find your server](services.md#if-the-frame-cannot-find-your-server).

## An update did not install

Open **Settings** and read **Updates**. It tells you what went wrong.

If the new version did not start, Gatefold put back the old version by
itself. To read the log of the update, connect to the Pi and type:

```sh
journalctl -u gatefold-update -n 100
```

If the web UI does not open after an update, put back the old version by
hand. The `reset-failed` command is necessary if systemd stopped the
service after too many starts:

```sh
sudo install -m 0755 /usr/local/lib/gatefold/gatefold.previous /usr/local/bin/gatefold
sudo systemctl reset-failed gatefold
sudo systemctl restart gatefold
```

## Uninstall Gatefold

```sh
sudo systemctl disable --now gatefold gatefold-update.path
sudo rm /etc/systemd/system/gatefold.service /etc/systemd/system/gatefold-update.path /etc/systemd/system/gatefold-update.service
sudo rm /usr/local/bin/gatefold
sudo rm -r /usr/local/lib/gatefold /var/lib/gatefold
```

The last command deletes your photos, settings and linked accounts.

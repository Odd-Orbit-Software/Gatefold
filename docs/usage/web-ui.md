# Use the web UI

The web UI is the control panel of the frame. Open it on a phone or a
computer on the same network as the frame:

```text
http://gatefold.local:8080
```

If `gatefold.local` does not open, use the IP address of the Pi, for example
`http://192.168.1.104:8080`.

The first time, the web UI asks for a setup code and a new password. Read
[serve.md](serve.md), step 3.

## Screens

The web UI has four screens. On a phone, the tabs are at the bottom. On a
computer, they are at the top.

| Screen | What it shows |
|---|---|
| **Now** | The photo on the frame, in the six panel colours. Under it, the state in words, the time of the next photo, and the last refresh. **Next photo** shows the next photo now. |
| **Photos** | All photos, newest first. Each photo has a catalogue number, for example GF-0007. **Add photos** opens the camera roll on a phone. |
| **Services** | Music and video accounts. This screen comes in the next release. |
| **Settings** | The frame, the slideshow, the refresh speed, the now-playing layout, the photo colour and the password. Gatefold saves each change at once. |

## Add photos

1. Open **Photos**.
2. Tap **Add photos** and select one or more photos.

Gatefold accepts JPEG, PNG and WebP files of 50 MB or less. An iPhone
changes HEIC photos to JPEG when it sends them. Gatefold prepares each photo
for the panel in about 12 seconds on a Pi Zero 2 W. During this time, the
photo shows "Preparing".

## Change one photo

Tap a photo in **Photos** to open its page.

- **Crop:** tap or drag on the photo. The frame keeps the window around that
  point. Set the crop for landscape and for portrait. Gatefold then prepares
  the photo again.
- **In the slideshow:** turn this off to keep a photo but not show it.
- **Show on the frame now:** shows this photo at the next refresh.
- **Colour method:** Pimoroni or Gatefold for this photo only. Read
  [render.md](../design/render.md).
- **Delete photo:** tap it two times. A delete cannot be undone.

## Refresh speed

The speeds have the names of record speeds:

| Speed | Panel speed | Result |
|---|---|---|
| 33⅓ | NORMAL | Best colour. About 26 s. |
| 45 | MEDIUM | Balanced. About 23 s. |
| 78 | FAST | Fastest. About 14 s, with less colour. |

The times are for a panel that was idle for more than a minute. A panel that
refreshed less than 20 seconds before is faster.

## Live updates

The web UI receives each change from the frame at once, for example the end
of a refresh. If the connection stops, the top bar shows "Connecting to the
frame". The web UI connects again without your help.

## Log out

Open **Settings**, then select **Log out of this browser**. A password change
logs out all other phones and computers.

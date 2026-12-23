# Photos

When nothing plays, the frame shows your photos one after another. You add
and change them in the web UI.

![The Now screen of the web UI, with the photo on the frame and the time of the next photo](../images/ui-now.jpg)

## Open the web UI

Open `http://gatefold.local:8080` on a phone or a computer on the same
network as the frame. If that address does not open, use the IP address of
the Pi, for example `http://192.168.1.20:8080`. A button can also show the
address and a QR code on the frame. Read [Buttons](settings.md#buttons).

The web UI has four screens. On a phone, the tabs are at the bottom. On a
computer, they are at the top.

| Screen | What it shows |
|---|---|
| **Now** | The picture on the frame, in the six inks of the panel. Under it, the state in words, the time of the next photo and the last refresh. **Next photo** shows the next photo now. |
| **Photos** | All photos, newest first. Each photo has a catalogue number, for example GF-0007. |
| **Services** | Your linked music and video accounts. Read [Link your music and video](services.md). |
| **Settings** | The frame, the slideshow, quiet hours, the buttons and more. Gatefold saves each change at once. Read [Settings](settings.md). |

The web UI gets each change from the frame at once, for example the end of
a refresh. If the connection stops, the top bar shows "Connecting to the
frame", and the web UI connects again by itself.

## Add photos

1. Open **Photos**.
2. Tap **Add photos** and select one or more photos. On a phone, this opens
   the camera roll.

![The Photos screen with a grid of photos and their catalogue numbers](../images/ui-photos.jpg)

Gatefold accepts JPEG, PNG, WebP and HEIC files of 50 MB or less. It
prepares each photo for the panel in about 12 seconds on a Pi Zero 2 W.
During this time, the photo shows "Preparing". Gatefold prepares the
landscape and the portrait version together, so a change of orientation
shows at once.

Gatefold does not add a file that is already in the crate. The message
after the upload tells you how many photos are new.

The panel has six inks: black, white, red, yellow, green and blue.
Gatefold mixes them in small dots (a "dither") to make the colours of your
photo.

![A photo of a harbour as the panel shows it, in the six inks](../images/panel-photo.jpg)

## Change one photo

Tap a photo in **Photos** to open its page.

![The page of one photo, with the crop window for landscape](../images/ui-photo.jpg)

- **Crop:** tap or drag on the photo to choose the part to keep. The frame
  keeps the window around that point. Set the crop for landscape and for
  portrait. Gatefold then prepares the photo again.
- **In the slideshow:** turn this off to keep a photo but not show it.
- **Show on the frame now:** shows this photo at the next refresh.
- **Colour method:** Pimoroni or Gatefold, for this photo only. Read
  [Photo colour](settings.md#photo-colour).
- **Delete photo:** tap it two times. You cannot undo a delete.

## The slideshow

Set the slideshow in **Settings → Slideshow**:

- **Fill the frame** crops each photo to the frame. **Show the whole
  photo** adds borders in white or black.
- **Change the photo every** sets the time between photos, from 2 minutes
  to 24 hours. The default is 15 minutes.
- **Order** is **Shuffle** or **Upload order**. Shuffle shows every photo
  one time before it shows a photo again.

When music or video plays, the frame shows it in place of the photos. When
it stops, the frame goes back to the photo that it interrupted.

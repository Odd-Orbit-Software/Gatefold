# Render crate design

The `gatefold-render` crate changes a photo into an `IndexedFrame` for the
panel. Later, it will also draw the now-playing layouts. It uses
`gatefold-panel` for `IndexedFrame` and the palette.

## Photo pipeline

`render_photo(bytes, profile, orientation, fit, dither)` does these steps:

1. **Decode** (`decode.rs`): JPEG, PNG or WebP. For HEIC, the photo worker
   (`crates/gatefold/src/photos.rs`) first runs `heif-dec`, which writes a
   JPEG at quality 95. Then this step decodes the JPEG.
   - The decoder refuses images with a side longer than 12,000 px. It can
     allocate 200 MB at most.
   - It applies the EXIF orientation.
   - While each side of the image is at least four times the target side, it
     halves the image with a 2 × 2 average. This is fast and decreases the
     memory for the next steps.
2. **Fit** (`fit.rs`):
   - `Cover`: fill the screen and crop the remainder. The focus point (0–1 on
     each axis) stays as near the centre as possible.
   - `Contain`: show all of the image, centred, on a solid colour.
   - The resize uses Catmull-Rom.
3. **Orientation:** in portrait, Gatefold fits the image at 1200 × 1600, then
   turns it a quarter turn anticlockwise into panel rows. The viewer's top
   edge is the panel's right edge.
4. **Dither** (`dither.rs`): see below.

## Dither

| Method | Use |
|---|---|
| `Pimoroni` (default) | Photos and covers. The method of Pimoroni's `inky` library |
| `FloydSteinberg` | Photos and covers. Gatefold's method in linear light |
| `Atkinson` | Higher contrast and cleaner flat areas, but less detail in very dark and very light tones |
| `Nearest` | Flat graphics that use only palette colours. No tone scaling |

### Pimoroni method

`inky` 2.8.0 sends each image through Pillow:
`Image.quantize(6, palette=<palette at saturation 0.5>, dither=FLOYDSTEINBERG)`.
Gatefold has a port of Pillow's code (`topalette` in
`libImaging/Convert.c`, Pillow 13.0.0):

- It uses integer arithmetic on the gamma-encoded sRGB values (0–255).
- It finds the nearest colour by squared RGB distance from the lowest corner
  of the 4 × 4 × 4 cache cell of the colour. The first palette entry wins a
  tie.
- It passes on all of the error, with Pillow's integer rounding. It does all
  rows from left to right.
- At the end of each row, Pillow stores the blue error values in the spare
  cell for all three channels. This looks like a Pillow bug, but the port
  keeps it, because it is part of the method.

The port gives the same pixels as Pillow. On 2026-12-19, we compared it with
Pillow on the owner's Pi, on two 1600 × 1200 test images: 0 pixels were
different. The test `pimoroni_dither.rs` compares the port with two small
fixtures from Pillow.

The palette of a 7-colour panel contains seven entries, in the order of
the native codes. `inky` 2.8.0 cannot quantize an image for the UC8159
with Pillow 13.0.0: `set_image` stops with `ValueError: empty palette`.
Thus we compared the port with the public Pillow call, `Image.quantize`
with the seven palette colours. On 2026-12-22, on the owner's second Pi,
0 pixels were different on a 600 × 448 colour chart.

**Why it is the default:** on the test images, the Pimoroni method gave
smoother hue blends and more shadow detail than the Gatefold method. It gave
no blotches. It is also two times faster on the Pi (0.62 s against 1.20 s for a
1600 × 1200 PNG). Its error diffusion in gamma-encoded values gives dark
areas more light dots than their real brightness. Thus the shadows look
lighter than the photo. A screen preview that scales the image down
also averages gamma-encoded values, which makes the Gatefold method look darker than
on the panel. Thus only the panel can show which method is better.

### Gatefold method

The Gatefold error diffusion has these rules:

- **Linear light.** The error diffusion works in linear light. Thus a mix of
  black and white dots has the brightness of the grey that it replaces.
- **One space for selection and error.** Gatefold selects the nearest palette
  colour in the same linear space, divided into luminance and two opponent
  colour axes. An earlier version selected colours in Oklab but diffused the
  error in linear light. The threshold between black and white was then in
  the wrong place, and a grey of 220 became all white.
- **Colour weight 2.** A colour difference counts two times as much as a
  luminance difference. With a lower weight, a neutral grey selected red,
  green and blue dots, because their mix has the same luminance. The grey
  then became coloured noise.
- **Tone scaling.** Before the diffusion, Gatefold scales each channel from
  the image range into the range from the palette black to the palette
  white. The panel white is darker than a screen white. Without this step,
  all tones above the palette white became one flat white area.
- **Error share 0.95.** Each pixel passes on 95 % of its error. With 100 %, some
  errors that the palette could not resolve travelled more than 100 rows
  down a test image. They made a dark area flat black.
- **Error limit 0.35.** One pixel passes on at most 0.35 (linear light) on
  each channel.
- **Serpentine rows** (left to right, then right to left). This prevents the
  diagonal patterns of one direction only.

## Measurements

| Check | Result |
|---|---|
| Greys 100, 128, 160, 188 and 220 | Only black and white dots. The white share is within 1 % of the linear-light value |
| Ten real-world colour patches, average colour error | 0.235 in total (linear light), with the placeholder palette |
| 12 MP JPEG on the Pi Zero 2 W | 6.4 s, peak memory 155 MB |
| 1600 × 1200 PNG on the Pi Zero 2 W, Gatefold method | 1.2 s, peak memory 21 MB |
| 1600 × 1200 PNG on the Pi Zero 2 W, Pimoroni method | 0.62 s |
| Pimoroni method against Pillow, two 1600 × 1200 test images | 0 different pixels |

The test `report_patch_errors` shows the patch errors:

```sh
cargo test -p gatefold-render -- --ignored --nocapture
```

## Panel comparison (2026-12-19)

The owner compared the two methods on the panel, in daylight, with three of
their own photos at NORMAL speed. The photos are private and are not in the
repository.

| Photo | Colourfulness | Better method | Notes |
|---|---|---|---|
| Lake, bright, many colours | 52.9 | Pimoroni | Warmer and truer skin, foliage and water |
| Town view, bright | 33.5 | Pimoroni | The Gatefold method has a cool, grey-blue cast |
| Black cat, dark, muted | 26.7 | Gatefold | More detail in the dark fur |

Results:

- The Pimoroni method gives more colour depth. It makes dark areas, such as
  the cat's fur and sunglasses, solid black.
- The Gatefold method keeps more shadow detail. It has two faults: a cool
  cast that removes colour depth, and white dots in dark areas next to bright
  ones.
- A shadow lift (`tone::lift_shadows`) before the Pimoroni method:
  - Amount 0.6 made a good difference on the cat photo. The Gatefold method
    was still better on that photo.
  - Amount 1.0 made the cat photo too bright, and the fur lost detail.
  - Amount 0.6 on the lake photo "looks really good" (the owner).

Decision: the `dither` setting has a new value, `auto`, which is the default.
`auto` measures the colourfulness (Hasler and Süsstrunk, 2003) of each
photo:

- Below 30: the Gatefold method, with no shadow lift.
- 30 or more: the Pimoroni method, with a shadow lift of 0.6.

The limit of 30 comes from three photos only. For this reason, the owner can
set the method for each photo (`auto`, `pimoroni` or `gatefold`). The
colourfulness measured in Rust agrees with a Python measurement of the same
photos.

The shadow lift scales the three channels of a pixel by the same value. The
hue and the saturation do not change.

## Palette photo (2026-12-19)

A phone photo of the six bands at NORMAL speed, in daylight, gave these
colours. They are the median of an area with no reflections, before any
correction:

| Colour | Photo (sRGB) | Model (sRGB) |
|---|---|---|
| Black | 41, 37, 59 | 0, 0, 0 |
| White | 157, 167, 176 | 208, 209, 210 |
| Yellow | 187, 174, 67 | 231, 222, 35 |
| Red | 105, 26, 35 | 205, 36, 37 |
| Blue | 20, 58, 126 | 30, 29, 174 |
| Green | 34, 55, 51 | 29, 173, 35 |

The phone set its own exposure and white balance, so the values are relative
only. The model palette is the average of Pimoroni's saturated and
desaturated palettes. The photo shows these differences:

- Green is much darker and bluer than the model. It is near Pimoroni's
  saturated green (58, 91, 70).
- Red is darker than the model.
- Black is not black. This agrees with the shadow results above.

A calibrated measurement needs a grey card in the photo and a fixed white
balance. Until then, the dither does not use these values.

## Open items

- **Gatefold method:** remove the cool cast and the white dots in dark areas.
  Then compare it again with the Pimoroni method on muted photos.
- **Auto limit:** check the limit of 30 with more photos.
- **Palette:** measure the panel colours with a grey card and a fixed white
  balance. Then try the Gatefold method with the measured colours.
- **Memory:** a JPEG decoder that decodes at a smaller scale (DCT scaling)
  would decrease the time and the peak memory for large photos.
- **Colour profiles:** Gatefold ignores embedded ICC profiles. Photos in
  the P3 colour space (many phones) look a little less saturated than they should.

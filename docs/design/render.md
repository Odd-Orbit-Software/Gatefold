# Render crate design

The `gatefold-render` crate changes a photo into an `IndexedFrame` for the
panel. Later, it will also draw the now-playing layouts. It uses
`gatefold-panel` for `IndexedFrame` and the palette.

## Photo pipeline

`render_photo(bytes, profile, orientation, fit, dither)` does these steps:

1. **Decode** (`decode.rs`): JPEG, PNG or WebP. HEIC comes later.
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
| `FloydSteinberg` (default) | Photos and covers |
| `Atkinson` | Higher contrast and cleaner flat areas, but less detail in very dark and very light tones |
| `Nearest` | Flat graphics that use only palette colours. No tone scaling |

The error diffusion has these rules:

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
| 1600 × 1200 PNG on the Pi Zero 2 W | 1.2 s, peak memory 21 MB |

The test `report_patch_errors` shows the patch errors:

```sh
cargo test -p gatefold-render -- --ignored --nocapture
```

## Open items

- **Palette:** the palette is a placeholder. A daylight photo of the panel
  will give the measured colours. The dither then uses the real colours.
- **Shadows:** in linear light, the darkest fifth of the tones becomes almost
  black. This agrees with the average brightness, but the real panel black is
  not perfectly black, so shadow detail can disappear. A shadow lift (a tone
  curve before the dither) is possible. We must compare the two on the panel
  with real photos.
- **Memory:** a JPEG decoder that decodes at a smaller scale (DCT scaling)
  would decrease the time and the peak memory for large photos.
- **Colour profiles:** Gatefold ignores embedded ICC profiles. Photos in
  the P3 colour space (many phones) look a little less saturated than they should.

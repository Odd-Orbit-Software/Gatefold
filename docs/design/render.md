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

### Colours that the Pimoroni method loses (2026-12-22)

On the 13.3" panel, a cover with pink art on a pink ground (sRGB 223, 142,
218) was a white square. The cause is in the Pimoroni method:

- The method selects the nearest ink by plain RGB distance. It clips each
  value plus its error to the range 0 to 255.
- The pink has more red and more blue than the white of the panel (208,
  209, 210). Thus white is the nearest ink, and the error of the green
  channel grows.
- White is also the nearest ink for a pure magenta (255, 0, 255). The clip
  removes the remaining error. The area stays white.

On the desktop, the Pimoroni method made 98 % of this cover white. The same
fault occurs for a pure cyan. The Gatefold method scales the tones into the
range of the palette first, and it shows the pink as red, blue and white
dots. The result is darker and more purple than the cover, because the
panel has no magenta ink.

`dither::pimoroni_colour_loss` measures the fault:

1. It makes a copy of the picture, 96 pixels on the long side.
2. It dithers the copy with the Pimoroni method.
3. It compares the mean colour of each block of 8 × 8 pixels before and
   after. The chroma of a block is its largest channel minus its smallest
   channel.
4. A block is lost if its chroma was 40 or more and the result keeps less
   than 40 % of it.

The result is the part of the blocks that are lost. `auto` uses the
Gatefold method if this part is 0.15 or more, also for a colourful picture.
This rule applies to photos and to covers. A selection of `pimoroni` by the
owner stays.

Measurements with the inks of the 13.3" panel:

- The pink cover: 1.00. A second pink cover: 0.91.
- Five usual covers and two photos: 0.00.
- A colour chart: 0.31.

With the inks of the 5.7" panel, the pink cover gave 0.00. The
limit of 0.15 comes from these desktop measurements only.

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

## Small panels

`is_small(profile)` is true when the long side of the panel is less than
1200 pixels. The small panels are 600 × 400 to 800 × 480. Their pixels
have almost the same real size as the pixels of the 13.3" panel, so a
small panel has room for much less.

| Panel | Pixels | Pixels for each inch |
|---|---|---|
| 13.3" | 1600 × 1200 | 150 |
| 7.3" | 800 × 480 | 128 |
| 5.7" | 600 × 448 | 131 |
| 4" (7 colours) | 640 × 400 | 189 |
| 4.0" (Spectra 6) | 600 × 400 | 180 |

A small panel has each layout of the 13.3" panel. `Layout::SMALL` is
equal to `Layout::ALL`. `Layout::on(profile)` gives the layout that a
panel shows. For a layout that the panel does not have, it gives
Standard. Each small layout is a new design for the size. It is not the
13.3" layout at a smaller scale.

The other kinds have their lists in `store.rs`, each with `SMALL`,
`for_panel(profile)` and `on(profile)`. The `SMALL` lists also have each
layout of their kind. `scene.rs` uses `on(profile)` before it selects the
scene. The button action for the next layout goes through the list of
the panel.

| Layouts | Module |
|---|---|
| Standard | `small.rs` |
| Tour Bill, Centre Label, Riso Print | `small_music.rs` |
| Cassette and case, Mixtape, Tape deck | `small_tapes.rs` |
| Tube | `small_video.rs` |
| Lobby one-sheet, Rental tape | `small_films.rs` |
| Listing, Admit One | `small_spoken.rs` |
| Off the shelf, Library book, Paperback, Open book | `small_books.rs` |
| On air, Archive tape | `small_shows.rs` |
| Parts that the later layouts share | `small_kit.rs` |

Standard and Riso Print draw each kind. For a film, a TV episode, an
audiobook or a podcast, `scene::flat_track` gives the texts to the music
layout.

### Standard on a small panel

`small::standard` shows four items: the cover, the title, the artist and
the state.

Each size is a part of the short side. Each text size has a lower limit
in millimetres, because a 4" panel has smaller pixels than a 5.7" panel.

| Item | Part of the short side | Lower limit |
|---|---|---|
| Margin | 0.054 | none |
| Title | 0.070 | 4.6 mm |
| Title, when it is long | 0.050 | 3.9 mm, and the artist size plus 1 px |
| Artist | 0.052 | 3.6 mm |
| Artist, when it is long | 0.042 | 3.2 mm |
| State line | 0.040 | 3.1 mm |

The layout has two compositions:

- **Cover above the text.** For a 4:3 panel in landscape and for each
  panel in portrait. The title hangs under the cover and has room for two
  lines. In portrait, the two lines have the full size. In landscape, a
  title of one line has the full size, and a title of two lines has the
  smallest size. The lines of a title have almost the same width. The
  state line is at the bottom margin. In portrait, a long title gets a
  third line when the panel has room for it.
- **Cover at the left.** For a panel of 3:2 and wider in landscape
  (`width × 100 ≥ height × 145`). The side of the cover is the height less
  the margins, and not more than 52 % of the width. The text is a block at
  the bottom of the column beside the cover. The last line of the block is
  on the bottom edge of the cover. The title has a maximum of three lines.

The state line shows the service in capitals with letter space, in the
text weight. PAUSED is bold and comes before the service. If the line is
too wide, these steps apply in sequence:

1. The letter space decreases from 0.12 to 0.06 and then to 0.02 of the
   type size.
2. PAUSED goes on its own line above the service. The cover at the left
   and the portrait composition have room for this line.
3. The service gets "…".

With the smallest letter space, AUDIOBOOKSHELF fits in the narrowest
column (4.0", landscape).

The ground has the colours of the cover, from a source of 3 pixels in
width. Thus it has no shape of the cover. The 13.3" layout uses 6 pixels.
The ground becomes black where the text starts, so the text is on black.
With the cover above the text, that position is the bottom edge of the
cover. With the cover at the left, it is the top of the title. The
maximum is three quarters of the height. The dither of the ground depends on the palette:

- **Spectra 6:** the Gatefold method, as on the 13.3" panel.
- **7 colours:** the Pimoroni method. On this palette, the Gatefold
  method puts green dots in a dark neutral area. The Pimoroni method
  spreads the error in gamma-encoded values, so a dark tone gets too many
  light dots. Before the dither, `ground` changes each value from sRGB to
  linear light. The values start at the colour of the black ink. The
  dither gives no dots to a darker value, and then the dots stop at a
  hard line. A fixed pattern of noise rounds the values, because dark
  values are smaller than one step of 8 bits.

With no cover, the ground is black and the layout shows a white record.

### Tour Bill, Centre Label and Riso Print on a small panel

These three layouts are in `small_music.rs`. They use the sizes of
Standard (`Sizes`). Each one keeps the one idea of its 13.3" layout.

- **Tour Bill** is a gig poster. The ground is one ink from the cover.
  The title is across the full width in the largest capitals that fit:
  one line when that keeps the capitals large, two lines if not. The
  cover is below it at the left. The artist is beside the cover in the
  second ink, on one line. A long name becomes smaller, then gets two
  lines. FROM (the album) and NEXT are rows at the bottom of that column.
  A band at the foot has the service, and PAUSED at the right. In
  portrait, the title has a maximum of three lines, the cover is in the
  centre and the artist is below it. Portrait has no FROM.
- **Centre Label** is a record half out of its sleeve, on one ink of the
  cover. `record` draws the record for the size: the grooves are 3 to 6
  pixels apart, and the label has no text. Two labels are at the right
  of the record: the service, then NOW PLAYING or PAUSED. NOW PLAYING
  has only an outline, and PAUSED is on a solid field. NEXT is below
  them. The title is below the record at the right, with a rule and the
  artist in capitals under it. In portrait, the two labels are in a row
  above the sleeve. If the two do not fit there, NOW PLAYING goes away,
  and PAUSED stays.
- **Riso Print** is white paper. The cover is at the left, and a frame in
  the second ink is out of register with it. The service and the state
  are at the top of the column beside the cover. The title is below
  them, with one ink to a line. Then come the artist and the album. NEXT
  is at the bottom of the column. In portrait, the cover is above the
  title and the artist.

Three rules keep an item in the same position from track to track:

- **The rows of Tour Bill** have one form for each panel (`RowForm`). The
  form comes from the smallest room that the panel can give the rows:
  the lowest title and an artist of two lines. `Large` has the value
  below its label in the size of the artist. `Stacked` has it there in
  the smallest size. `Inline` has it at the right of its label. The
  5.7" and 7.3" panels use `Large`, and the 4" panels use `Inline`. An
  inline value that is too long gets a second line if the rows then fit.
  If they do not fit, it gets "…".
- **A tall portrait panel** has a height of 1.5 times its width or more:
  the 7.3" and the 4" panels. Tour Bill gives the title four lines there
  and keeps a row for NEXT below the artist. Riso Print adds the album
  and NEXT at the foot if the cover can keep the full width. Centre
  Label shows NEXT below the record if the title leaves the room.
- **No hole in portrait.** Tour Bill puts the cover in the centre of the
  room between the title and the artist. Centre Label does the same
  for the sleeve and the record if no NEXT shows below the record. Their
  room is between the labels and the title.
- **A long title in Riso Print** gets more room in steps
  (`RisoColumn::fit`), and "…" is the last step. First the album goes
  away. Then the artist becomes smaller and the title gets a fifth line.
  Then the title can go down to the smallest title size of Standard
  (3.9 mm). Then NEXT goes away.

Riso Print has its own rule for the second ink on a small panel
(`small_riso_inks`). A yellow frame is weak on white paper, and yellow
text is not legible there. Thus yellow is the second ink only if the
cover has yellow. Then the frame is yellow and the second title line is
black. If the cover has one ink, the second ink is red for a blue cover
and blue for the others. The 13.3" layout does not use this rule.

The title of these layouts is not smaller than the title size of
Standard (4.6 mm), but Riso Print can use the smallest title size. The
box of a title is 4 pixels narrower than its column. The ink of a heavy
letter can be 1 or 2 pixels wider than its advance, and the margin must
stay empty.

### Tube, Listing and Admit One on a small panel

`video::render` and `spoken::render` send a small panel to
`small_video.rs` and `small_spoken.rs`. The layouts use the sizes of
Standard (`Sizes`).

**Tube** (`small_video::tube`) is a portable television in a room, with
a white wall and a red floor. It uses the traced television of the 13.3"
layout (`video::television`). The set is not wider than a 4:3 set, and a
wide still fills the screen of that set.

- Landscape: `landscape` gives the scale of the television, the line of
  the floor and the text column. The television is at the left and is
  not wider than 52 % of the panel. The tip of the aerial stays in the
  margin. The floor has room for the feet and for the labels below them,
  and is 24 % of the height or more. The text column is at the right of
  the television, and its last line is above the line of the floor.
- Portrait: the television is in the centre, on a band of floor. The
  text is below the band, at the left. The text of the item gives the
  size of the television. On a tall panel, the width gives the size, and
  the room that the television does not use is wall above it. If the
  text leaves the television less than 45 % of the width (`TV_LEAST`),
  the headline becomes lower to give it room. The headline is not lower
  than 12 % of the height.
- The name of the show or the film is the headline, in tall capitals.
  `Headline` uses the condensed bold face with a vertical stretch of
  1.75 to 2.3. In landscape it has a maximum of three lines in 36 % of the
  height. A name that is too long gets five lines in the full height of
  the wall and the smallest title size. In portrait it has two lines,
  then four.
- A TV episode has a yellow box with a hard shadow (`series_box`). The
  box shows "SERIES 2 · EPISODE 5", or "S2 · E5" in a narrow column. The
  episode title is below it (`episode_row`). Lines come before size. The
  title is on one line if it keeps 85 % of the row size. If not, it gets
  two balanced lines at the largest size that fits. It gets the smallest
  size only on two lines.
- A film has one row of facts: the year and the runtime (`facts`), with
  the rating on a red label after them. A narrow row shows the runtime
  only. If that does not fit, it shows the year only.
- Two labels show the state and the service (`labels`). NOW WATCHING has
  an outline. PAUSED has the same place. The service is on black. In
  landscape they are on the floor at the bottom right.

**Listing** (`small_spoken::listing`) is a radio-guide listing.

- A black band at the foot is 15 % of the short side. It shows AUDIOBOOK
  or PODCAST at the left and the service at the right (`foot_fit`).
- Landscape: the cover has all the height above the band. A slab of one
  ink from the cover is at the top of the column beside it. The slab
  shows the series and the part, or the show and the episode number. A
  narrow slab has these on two lines (`slab_is_narrow`), so the number
  stays. A slab with no text is a thin bar of the ink.
- The title is below the slab, in heavy capitals, with a maximum of six
  lines. The credits are at the foot of the column under a heavy rule.
  They are READ BY and WRITTEN BY for a book, and FROM and OUT for an
  episode.
- `column_fit` fits the title with two credits, with one and with none.
  The title is the hero. A credit stays only if the title is complete
  with it. The title must also keep 80 % or more (`CREDIT_KEEPS`) of the
  size that it has with fewer credits. These steps use a largest title
  of 2.4 times the title size. Then a title with spare room becomes
  larger, to 3.4 times the title size (`TITLE_GROWS`), so the column has
  no hole. A title at the limit of the width can still have room below
  it. Then it gets one more line (`stacked_fit`), if it keeps 90 % of
  its size. A title of four lines or more must keep 95 %.
- Portrait: the slab is across the top. The cover is 58 % of the width
  or less, with the credits beside it. The second credit shows only if
  the two are not higher than the cover. The last line of the title has
  a constant position above the band. The cover is in the centre of the
  room between the slab and the title.

**Admit One** (`small_spoken::ticket`) is an admission ticket for a
podcast episode. The ground is one ink from the cover, or yellow. The
ticket is white with a black outline.

- A perforation divides the stub from the main part. In landscape the
  stub is the left 27 % of the ticket. In portrait it is the top 27 %.
- `stub_words` gives the text of the stub. With an episode number, it is
  EPISODE, the number and the short date. With no number, it is the
  month, the day and the year. With no number and no date, it is PODCAST
  and ADMIT ONE.
- The main part has the show art with the name of the show beside it.
  The episode title is the hero, with a maximum of five lines. A rule
  and a foot line show PODCAST and the service. The publisher does not
  show.
- The name of the show is not larger than 75 % of the size of the
  episode title (`show_most`). A name of two words or more gets two
  lines beside the art, if it keeps its size.
- The show art has four sizes (`ART_SIDES`). It keeps its largest size
  if the title is then complete and has 1.45 times the title size or
  more. For a longer title, the art becomes smaller and gives its room
  to the title. The art also becomes smaller if the title is then 10 %
  larger or more (`ART_GIVES`).
- Portrait: the last line of the title has a constant position above the
  rule. The show art is in the centre of the room above the title.

The foot line of Listing and Admit One keeps the service name
(`foot_fit`). The letter space becomes smaller first. Then the kind word
becomes smaller (`KIND_SCALES`). Then the kind word gets its short form:
PAUSED only, or no word for an item that plays. "…" in the service name
is the last step.

With no picture, `art_or_title` shows the name in capitals in the field.
For a small field, the inset and the smallest text size are parts of the
side of the field.

### The later layouts on a small panel

The layouts in `small_tapes.rs`, `small_films.rs`, `small_books.rs` and
`small_shows.rs` share their parts in `small_kit.rs`:

- `Column` is a title with one second line and a list of rows. The first
  row goes away first. `Column::fit` tries first to keep the rows with a
  title of 80 % of its largest size or more (`TITLE_KEEPS`). If the title
  then loses letters, the rows go away one at a time. A second line that
  is too long gets two balanced lines before it gets "…". The forms with
  a complete second line come first. Thus a row goes away before the
  second line loses letters.
- `Labels` is the state and the service as two labels. They are in a row
  if they have room, and one above the other if they do not. A usual
  state (NOW PLAYING) goes away before the service loses letters. PAUSED
  does not go away. `Labels::draw` gives the box of the labels, so a
  layout can put text beside them.
- `best_plan` selects the size of a drawing. The plans go from the
  largest drawing to the smallest. The first plan with a complete title
  applies. A later plan applies if it shows more: a complete second
  line, then more rows. It also applies if it shows the same items with a
  title that is 10 % larger or more (`TITLE_GAINS`).
- `first_fit` gives the first form of a text that has room. A date has a
  long month, then a short month. "EPISODE" becomes "EP". "Written by"
  becomes "by".
- `cassette` is a flat cassette for the music layouts.

Each layout has a ground of one ink from the picture. It has a constant
ground if the picture gives no ink:

| Layout | Ground with no ink | The idea that stays |
|---|---|---|
| Cassette and case | Red | The cover is the card of the case. The cassette is out of the case. |
| Mixtape | Yellow | The queue is a numbered track list on ruled paper. |
| Tape deck | Blue | The lit key shows the state. |
| Lobby one-sheet | Red | The poster is in a frame of cinema lamps. |
| Rental tape | Blue | The poster is the sleeve. The tape has the state on its label. |
| Off the shelf | Blue | The book is face-out on a shelf of your other books. |
| Library book | Yellow | The card and the due date stamp. |
| Paperback | White | The book as an object, with the title beside it. |
| Open book | Green | The cover and the title page as two pages, with a ribbon. |
| On air | Blue | The studio sign shows the state. |
| Archive tape | Red | An open reel behind the typed card of its box. |

Notes for each module:

- **`small_tapes.rs`.** In Cassette and case, the cassette has three
  sizes (`CASSETTE_SHARES`) and `best_plan` selects one. Thus the tape
  does not hide NEXT, and it does not take room from the title. An album
  with the name of the artist shows one time, here and in Tape deck. An
  album that is too long for the card does not show. In Mixtape, the
  labels have one place for each orientation (`card_labels`). In
  landscape, the place is the foot of the card. In portrait, it is the
  line of the word MIXTAPE. If the two labels do not fit there in a row,
  the two go to the foot.
  All the titles of the list have one size. A title that is too long for
  one rule uses a second rule if a rule is free. The rules of
  the card use all the height of the card. The distance between two rules
  becomes larger for a short list, to a maximum of 1.5 times. The artist
  of each track shows only if all the tracks then have room and no artist
  loses letters. In portrait, Cassette and case and Tape deck give the
  text more room before NEXT goes away (`best_plan`). The cover and the
  cassette then become smaller. In Tape deck, the PLAY key is green and
  the PAUSE key is yellow. The key words have short forms (REW, FWD) for a narrow panel.
- **`small_films.rs`.** In Lobby one-sheet, the lamps are yellow discs
  when the item plays and white rings when it does not. The plate below
  the poster shows the state as a word, because a colour is not
  sufficient. In Rental tape, the video tape has four sizes in landscape
  and two in portrait, and `best_plan` selects one. The tape is not
  narrower than its state word. Thus, on a panel with large text, the
  last plans make the title smaller, and the row of facts stays. For a
  picture that is wider than 1.3 times its height (`wide`), the two
  layouts have a different arrangement in landscape. The picture is at
  the top left, and `wide_text` puts the name below it across the frame.
  `wide_text` gives the name one, two or three lines, and uses the
  number of lines that gives the largest complete name. In Lobby
  one-sheet, `Side` is a column beside the frame for the episode title
  and the facts, one fact to a line. In Rental tape, the tape is at the
  right of the sleeve.
- **`small_books.rs`.** In Off the shelf, the spines are not higher than
  1.25 times the cover, and the title gets the room that stays. A spine
  shows the title of a book from the library only if all the title has
  room (`spine_run` draws vertical text). In landscape, the author has a
  place at the left of the labels ("Written by", then "by"). A usual
  state goes away before the author goes away. In Open book, the series
  goes on two lines (the name, then "BOOK 2") if one line is too long. If
  the page then has no room for all the credits, the series shows only
  "BOOK 2", and then the series goes away. A credit goes away only after
  the series. In portrait, the cover has three sizes. The layout uses
  the largest cover that shows the most items. The series goes away
  before the title loses letters. A
  reader that is too long for the page does not show. In Paperback, the
  book and the text are one group, in the middle of the height.
- **`small_shows.rs`.** In On air, the text and the service are one
  group, in the middle of the height of the art and the sign. In
  portrait, the art has three sizes and `best_plan` selects one. Thus the
  art becomes smaller before the episode row goes away. In Archive tape,
  the typed rows are PROGRAMME, NUMBER and DATE, in cells with a rule
  between them (`typed_block`). If the card has no room for three rows,
  `typed_for` gives two rows: PROGRAMME, and EPISODE with the number and
  the date. A usual state goes away before a typed row goes away.
  After a pause on a short card, the labels and the rows come nearer to
  each other (`typed_tight`) before a row goes away. In portrait, the
  card has the art, the typed rows and a row of labels, and
  the reel gets the room that stays.

A row of facts for Riso Print (`small_music::whole_parts`) loses its last
fact first: "Series 2 · Episode 5 · 2023 · 52 min" becomes "Series 2 ·
Episode 5 · 2023". A fact does not show as a part. In landscape, the text
of Riso Print starts beside an upright poster, with no empty band between
the two. In portrait, a long artist or a long episode title gets two
balanced lines before it loses letters.

#### Tests from earlier faults

`small_checks.rs` has the tests for these layouts. `Draw::line` keeps
each line of text that it draws (`DRAWN`), and `Draw::keep` keeps the box
of each drawing (`KEPT`). The two lists are in test builds only. The
tests draw each layout on each small panel, in landscape and in portrait,
and they make sure of these conditions:

- Each text has the smallest real size or more (`Sizes::small`).
- Each text is on the panel.
- No text is on a different text.
- No text is on a drawing, unless the layout puts it there (a sticker on
  a sleeve, a number on a disc).
- The title has all its letters for a usual title.
- PAUSED shows after a pause, and the service has all its letters.
- Each frame has only the inks of the panel, with and without a picture.

The scenes are the faults that the owner and the reviews found:

| Scene | The earlier fault |
|---|---|
| "Frost Is All Over", two artists, NEXT "Crowns Of England", paused | On the 13.3" panel, the tape hid NEXT in Cassette and case. |
| "Cod Liver Oil & the Orange Juice", a pink cover, an album with the name of the artist | A pink cover gave no ink and no picture. |
| A title of 12 words, a long artist, "YouTube Music", paused | A title lost letters while a less important item kept its room. |
| No artist, no album, no next track, "Audiobookshelf", paused | A service name lost letters, and PAUSED went away. |
| A book with a long series and a long author | A row lost the end of a name. |
| A book or an episode with no series, no number and no date | An empty place stayed in the layout. |
| An episode with a long name of the show | The show was as large as the episode title. |
| A podcast episode with a number and a date, in portrait | In Archive tape, the reel kept its size and the typed rows went away. |
| A book with an author, playing and paused, in landscape | In Off the shelf, the author showed only after a pause. |
| The music scenes in Mixtape | One list had three text sizes. |
| A TV episode with a 16:9 still, in landscape | Half of the frame was empty in Lobby one-sheet and Rental tape. |
| A book with a series, a reader and an author | In Open book, the series stayed and the author went away. |
| The music scenes in portrait | In Cassette and case and Tape deck, NEXT went away while the cover kept its size. |
| A paused podcast episode with a number and a date | In Archive tape on 640 × 400, the number and the date went away. |

### The address screen on a small panel

`address::Metrics` holds the sizes of the address screen. The 13.3" panel
keeps its fixed sizes. A small panel gets sizes from its short side and
its pixel density. It also gets a shorter help text, and its code is not
wider than half of the panel. The lower limit of the address is 2.8 mm, so
that the longest IPv4 address with a port stays on one line.

A small panel also uses its room in a different way (`Metrics::tight`):

- The white quiet zone of the code is a part of the margin. In landscape,
  the text column gets the width that this gives.
- In portrait, the code has the largest module size with which the code
  and the text fit. The full quiet zone stays on the panel.
- A no-break space keeps "5 minutes" on one line. `text::pieces` does not
  break a line at a no-break space.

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

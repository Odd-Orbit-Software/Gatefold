# Plan: eight new now-playing layouts

Status: the three music layouts are in version 1.3.0. The three audiobook
layouts are in version 1.4.0. The owner approved each of these layouts
from its renders. The two podcast layouts are built, also in version
1.4.0. The owner approved On air from its renders.

The design references are the eight mockups in
[mockups/themes](mockups/themes/README.md). Keep them unchanged.

## The layouts

| Kind | Setting value | Name in the web UI | Mockup |
|---|---|---|---|
| Music | `cassette` | Cassette and case | `music-cassette-case.png` |
| Music | `mixtape` | Mixtape | `music-mixtape.png` |
| Music | `tape-deck` | Tape deck | `music-tape-deck.png` |
| Audiobook | `library` | Library book | `audiobook-library.png` |
| Audiobook | `paperback` | Paperback | `audiobook-paperback.png` |
| Audiobook | `open-book` | Open book | `audiobook-open-book.png` |
| Podcast | `on-air` | On air | `podcast-on-air.png` |
| Podcast | `archive-tape` | Archive tape | `podcast-archive-tape.png` |

Each layout has a landscape and a portrait version. The current layouts
do not change. The defaults do not change.

## Rules for all the layouts

- No bar along the bottom. The state is NOW PLAYING, NOW LISTENING or
  PAUSED. The state and the service name are on a sticker, a stamp, a
  label or in a corner, as the mockups show.
- Trace each drawing from its mockup. Read the corners and the sizes from
  the mockup, and compare each render with the mockup before the owner
  sees it.
- The rules of the other scenes apply: the six panel inks, solid text at
  28 px or more, no account names, and no invented data.
- The mockups show some data that Gatefold does not have. The layouts
  replace it with real data or leave it out:

  | Mockup | Layout |
  |---|---|
  | Due dates on the library card | One stamp: DUE DATE, a date one week after today, and the service. The owner asked for this date as decoration |
  | A price on the paperback sticker | The number in the series, or no sticker |
  | The pocket on the library book | Not drawn. The card is on the cover |
  | The logo on the paperback spine, the lighthouse on the title page | Not drawn. The title page has a plain ornament |
  | A tape counter on the deck | A PAUSE key. The lit key shows the state: PLAY is green and PAUSE is yellow |
  | The tablet frame, stickers on the covers | Not drawn |

- Tape conventions are decoration, as T-120 and SP are on the VHS label:
  SIDE A and C90 on a cassette label.
- The library spine label shows the first three letters of the author's
  family name, as a library does. With no author, there is no label.

## Covers that are not the shape of the object

Audiobook covers are often square. Album covers are square. A book and a
cassette case are taller than they are wide. Gatefold must not crop or
stretch a cover to fit.

- **Book covers (Paperback, Library book).** Gatefold measures the cover.
  If the cover is a book shape (width ÷ height from 0.6 to 0.75), it fills
  the front of the book. Else, the cover keeps its own shape.
  - Paperback: the cover is at the top of the front. Under it is a band of
    one ink from the cover, with the title and the author.
  - Library book: the cover is a plate on a cloth binding with a gilt
    double rule. The title and the author are in gilt under the plate.
- **Open book.** The left page shows the cover as a plate at its own
  shape, centred, with a thin black frame.
- **Cassette case.** The front of the paper insert has the square cover at
  the top. Under it is a band with the artist and the album, as on a real
  cassette insert. The spine of the insert has the artist and the
  album. The service is on a stamp under the case.
- **Mixtape and Tape deck.** The cover is a square, as in the mockups.

## The music layouts as built

The code is in `crates/gatefold-render/src/cassette.rs`.

- **Cassette and case.** The case is a wireframe in the corner view of the
  mockup. The insert is one folded sheet: the front, the spine and the
  flap. A projective transform puts the cover and the text on the traced
  corners. The clear plastic is a dither of white over the ground. The
  state is on a yellow postage stamp and the service is on a white one.
- **Mixtape.** The MIXTAPE headline, the cover, the tape with a yellow
  label behind a sheet of ruled paper, and three lines of text. The sheet
  shows this track and the next two tracks. The state is on a round red
  stamp. The service is on a green stamp.
- **Tape deck.** The deck is an outline on the ground. The tape is behind
  a glass door with bands of light. The state is on a tab at the top of
  the cover and on the lit key. The service is on an outlined stamp.

## The audiobook layouts as built

The code is in `crates/gatefold-render/src/book.rs`.

- **Library book.** A hardback in the corner view of the mockup, as a box
  with a flat spine. The boards go past the pages, and the pages are set
  back. The spine has the class label. The card lies on the cover with
  the title, the credits and the date stamp. The service and the state
  are on two labels at the top.
- **Paperback.** The book is on its traced corners: the fold between the
  front and the spine is toward the viewer. The spine has the title and
  the number in the series. The state is on a sticker. The title and the
  credits are in a column at the right, and the service is on a blue box.
- **Open book.** The spread is flat. The left page has the cover as a
  plate. The right page is the title page. The ribbon is red, or yellow
  on a red ground. A label at the bottom right has the state and the
  service.

## Off the shelf, drawn again

The owner selected a new drawing for the layout `shelf` on 2026-12-20. It
is in version 1.5.0. The mockup is `audiobook-off-the-shelf.png`. The
code is `shelf()` in `crates/gatefold-render/src/spoken.rs`.

- The ground is the main ink of the cover. It is blue if the cover has
  no main ink.
- The words OFF THE SHELF are behind the row. `tall_line()` makes the
  capitals taller, because the headline font is wider than the letters
  of the mockup.
- The row has six spines in landscape and four in portrait. Each spine
  shows the title and the family name of the author of a different book
  from the same library. A long title has two lines.
- The providers give the list: `Client::shelf()` in
  `crates/gatefold-providers`. Audiobookshelf and Jellyfin have it. The
  account task reads the list one time for each book. A spine without a
  book has bands only.
- The book that plays is in front of the row and the board. It has the
  title, the cover at its shape, WRITTEN BY, READ BY and the series.

## Centre Label, drawn again

The owner selected a new drawing for the layout `centre-label` on
2026-12-20. It is in version 1.5.0. The mockup is
`music-record-and-sleeve.png`. The code is `centre_label()` and `vinyl()`
in `crates/gatefold-render/src/nowplaying.rs`.

- The ground is the main ink of the cover, or yellow. The label of the
  record is the second ink of the cover, or red.
- The record has a plain rim, fine grooves, two gaps between tracks and
  a plain band of dead wax around the label. A white wedge is the shine.
  In the wedge, only each third groove shows.
- The text on the label stays on the label. Each line has the width of
  the label at its height.
- The title is at the right, in capitals that `tall_block()` makes
  taller. A long title has a maximum of six lines.
- Two rules go behind the record. The artist is under the first rule and
  the next track is under the second rule. The rules stay if there is no
  text.
- In portrait, the record comes out to the right, and the text is below.

## Rental tape, drawn again

The owner selected a new drawing for the video layout `rental` on
2026-12-20. It is in version 1.5.0. The mockup is `film-rental-tape.png`.
The code is `rental()`, `case()` and `tape()` in
`crates/gatefold-render/src/video.rs`.

- The sleeve and the tape are solid objects in perspective. Each face is
  a flat drawing on four corners. The corners are traced from the mockup.
- The sleeve stands at the left. Its front is the poster on a white
  card, with the VHS mark, HI-FI STEREO and a round BE KIND REWIND
  sticker. Its spine has a yellow price sticker, the title and the thumb
  notch. Its top is black.
- The tape lies in front of the sleeve. Its top has a pattern of white
  dots, a white line around it, two windows and a paper label.
  - The left window shows the full reel. The side of the pack has a half
    tone, which gives the pack depth.
  - The right window shows the reel that is almost empty.
  - The long side has a label with the title. The end has the step of
    the hinge and the line of the door.
- The dot patterns are made in panel pixels after the face is turned.
  Thus the patterns stay even.
- The title is at the top right, in capitals that `tall_block()` makes
  taller. The service is on a tag at the top left. The state is on a
  sticker at the bottom right.
- The text is white on a blue, green or red ground. The mockup has black
  text on blue, but black on blue is not clear on the panel.
- In portrait, the same group is smaller and at the bottom. The title is
  above it.

## Lobby one-sheet, drawn again

The owner selected a new drawing for the video layout `one-sheet` on
2026-12-21. It is in version 1.5.0. The mockup is
`film-lobby-lightbox.png`. The code is `one_sheet()` and `lightbox()` in
`crates/gatefold-render/src/video.rs`.

- The lightbox is a solid object in perspective. Its corners are traced
  from the mockup. It has a black side, a dark grey top and a dark grey
  front with a row of yellow bulbs: nine across and twelve down.
- The poster is in a white mount in the front. A black edge at the right
  and at the bottom of the mount gives it depth.
- A plate under the lightbox shows the state on a black label.
- The wall is the main ink of the poster, or blue. The floor is red. If
  the wall is red, the floor is blue.
- The text is black on a white panel, thus it is clear on each wall
  colour. The title has a maximum of three lines. The capitals become
  taller to fill the height.
- The year and the runtime are on one line. The rating is in a box with
  a black outline.
- The service is on a black chip in the top right corner.
- The mockup has a frame of a device and the labels "SERVICE:" and
  "STATE:". The layout does not have them.
- In portrait, the lightbox is at the top and the white panel is below
  the floor.

## Tube, the new Pick of the day

The owner selected a new drawing for the video layout `pick` on
2026-12-21, and gave it the name Tube. The value in the settings is
`tube`. The old value `pick` still loads. It is in version 1.5.0. The mockup is
`tv-tube-television.png`. The code is `tube()` and `television()` in
`crates/gatefold-render/src/video.rs`.

- The television is not drawn by hand. `scripts/trace-art.py` traces the
  mockup and writes `crates/gatefold-render/art/tv.bin`. The file has
  the closed lines of each colour of the television.
- `television()` fills the white, blue, dark blue and red areas on a
  black shape of the full television. Thus each black line is the same
  as the line in the mockup, and the lines join where the lines of the
  mockup join.
- The mockup has two blues. The panel has one. The front is blue. The
  side is blue and black in a fine pattern.
- The red stripe on the side is the floor in the shine of the case. It
  has the ink of the floor.
- The screen shows a wide picture if the service has one: the frame of
  an episode, or the backdrop of a film. Jellyfin and Plex give it.
- The television becomes wider to fit a wide picture, to a maximum of
  16 : 9. Only the straight part of the cabinet becomes longer. The
  corners, the dials, the feet and the aerial keep their shape.
- With no wide picture, the television is the same as the mockup and
  the screen shows the middle of the poster.
- A series view shows the poster, because a frame is from one episode.
- The words PICK OF THE DAY are not in the yellow box. The owner removed
  them.
- The mockup has a thin frame line around the picture. The layout does
  not have it.
- In portrait, the television is at the top and the text is below the
  floor.

## The podcast layouts

The owner selected these two from six mockups on 2026-12-20.

- **On air.** A light box with the words ON AIR, a broadcast microphone
  and the show art in a frame. Under them are the show, the title of the
  episode in large capitals, and the episode number and the date. The
  light box is lit when the episode plays and dark during a pause.
- **Archive tape.** An open-reel spool and its box. A typed label on the
  box shows the programme, the title, the number, the date and the
  producer. The show art is on the box. The title is in large capitals
  across the top. The box in the mockup is brown card, which is not a
  panel ink: the layout uses a panel ink.

A row or a line has no text when the service does not give its data.

## The podcast layouts as built

The code is in `crates/gatefold-render/src/broadcast.rs`.

- **On air.** The ground is one ink from the show art. It is blue if
  that ink is white, black or red, because the light box is red. The
  light box has a black side at the left and below. The microphone hangs
  in its yoke on two pins. The state and the service are on two labels.
- **Archive tape.** The title is in a white band. The scene below it is
  in a frame on one ink from the show art. The box is yellow card, or
  white card on a yellow ground. The reel has three windows that show
  the tape. In portrait, the reel is behind the box, on its centre line.

## Shared drawings

- A compact cassette, label side up (`cassette()` in `cassette.rs`): the
  shell, the label with its window, two hubs and the trapezoid at the
  bottom with its holes. Cassette and case and Mixtape use it. The
  moulded details use the dark grey of the VHS tape.
- The shapes that the layouts share are in `shapes.rs`: round rects, the
  dark grey moulding, triangles, lines and polygons.
- `Face` in `cassette.rs` puts a flat drawing on four traced corners. The
  cassette case, the library book and the paperback use it.

## Order of work

1. Done: the shared helpers and the compact cassette.
2. Done: Cassette and case, then Mixtape, then Tape deck. The settings,
   the web UI cards, the API and the handbook for these three.
3. Done: Library book, then Paperback, then Open book.
4. Done: the settings, the button cycle, the web UI cards and the API for
   the audiobook layouts.
5. Done: the handbook, `docs/usage/now-playing.md`, and its images.

6. Done: On air, then Archive tape, with the settings, the web UI cards,
   the API and the handbook for these two.

The owner worked on each layout in detail and does not want an impeccable
finish review of them. The test on the panel is not done.

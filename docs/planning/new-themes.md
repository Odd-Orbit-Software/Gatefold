# Plan: six new now-playing layouts

Status: approved by the owner on 2026-12-20. The three music layouts are
in version 1.3.0. The three audiobook layouts are not started.

The design references are the six mockups in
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

Each layout has a landscape and a portrait version. The current layouts
do not change. The defaults do not change.

## Rules for all six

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
  | Due dates on the library card | A stamp with the state |
  | A price on the paperback sticker | The number in the series, or no sticker |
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
  the front of the book. Else, the cover is at the top of the front at its
  own shape. Under it is a band of one ink from the cover, with the title
  and the author. Audiobook editions of books often look like this.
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

## Shared drawings

- A compact cassette, label side up (`cassette()` in `cassette.rs`): the
  shell, the label with its window, two hubs and the trapezoid at the
  bottom with its holes. Cassette and case and Mixtape use it. The
  moulded details use the dark grey of the VHS tape.
- The shapes that the layouts share are in `shapes.rs`: round rects, the
  dark grey moulding, triangles, lines and polygons.
- A book (`book.rs`, not started): the cover rule above, a spine, and
  pages at the edge. Paperback and Library book use it.

## Order of work

1. Done: the shared helpers and the compact cassette.
2. Done: Cassette and case, then Mixtape, then Tape deck. The settings,
   the web UI cards, the API and the handbook for these three.
3. Library book, then Paperback, then Open book. Show each render to the
   owner.
4. The settings, the button cycle, the web UI cards and the API for the
   audiobook layouts.
5. The handbook: `docs/usage/now-playing.md` and its images.

The owner worked on each music layout in detail and does not want an
impeccable finish review of them. After step 5, test on the panel.

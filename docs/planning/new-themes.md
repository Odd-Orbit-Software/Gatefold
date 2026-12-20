# Plan: six new now-playing layouts

Status: approved by the owner on 2026-12-20. Version 1.3.0.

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
- The rules of the other scenes apply: the six panel inks, solid text at
  28 px or more, no account names, and no invented data.
- The mockups show some data that Gatefold does not have. The layouts
  replace it with real data or leave it out:

  | Mockup | Layout |
  |---|---|
  | Due dates on the library card | A stamp with the state |
  | A price on the paperback sticker | The number in the series, or no sticker |
  | A tape counter on the deck | No counter. The pressed key (PLAY or PAUSE) shows the state |
  | The tablet frame, the MIXTAPE headline, stickers on the covers | Not drawn |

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
  album.
- **Mixtape and Tape deck.** The cover is a square, as in the mockups.

## Shared drawings

- A compact cassette, label side up (`tape.rs`): the shell, the label with
  its window, two reels and the trapezoid at the bottom with its holes.
  Cassette and case, Mixtape and Tape deck use it. The moulded details use
  the dark grey of the VHS tape.
- A book (`book.rs`): the cover rule above, a spine, and pages at the
  edge. Paperback and Library book use it.
- The helpers that the VHS tape uses (round rects, the dark grey moulding)
  move from `video.rs` to a shared module.

## Order of work

1. The shared helpers and the compact cassette.
2. Cassette and case, then Mixtape, then Tape deck.
3. The book, then Paperback, Library book and Open book.
4. The settings, the button cycle, the web UI cards and the API.
5. The handbook: `docs/usage/now-playing.md` and its images.

After steps 2 and 3, show the renders to the owner. After step 5, run the
impeccable finish review and test on the panel.

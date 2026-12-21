# Theme mockups

These eight mockups are the approved design references for the new
now-playing layouts: three for audiobooks, three cassette layouts for
music and two for podcasts. The owner approved the first six and selected
the two podcast mockups on 2026-12-20. Keep them unchanged.

- Origin: AI-generated with Google Gemini, model `gemini-3-pro-image`,
  aspect ratio 4:3, 1200 × 896 px, on 2026-12-20.
- Content: fictional. The book, the album, the podcast, the people and
  the cover art are synthetic. No real person, photo or account.
- The files in this folder have no bottom bar. The files in `with-bar/`
  are the first run, which had a black bar along the bottom. The owner
  asked for designs without the bar.
- Gemini added some things that the layouts will leave out. These are the
  tablet frame around the library book, the MIXTAPE headline, the stickers
  on the covers and the years on the due dates.

The real layouts use the actual cover art, the six panel inks and the
Gatefold fonts. Read [the plan](../../new-themes.md).

| File | Layout |
|---|---|
| `audiobook-library.png` | Library book |
| `audiobook-paperback.png` | Paperback |
| `audiobook-open-book.png` | Open book |
| `audiobook-off-the-shelf.png` | Off the shelf (the new drawing) |
| `music-cassette-case.png` | Cassette and case |
| `music-mixtape.png` | Mixtape |
| `music-tape-deck.png` | Tape deck |
| `music-record-and-sleeve.png` | Centre Label (the new drawing) |
| `podcast-on-air.png` | On air |
| `podcast-archive-tape.png` | Archive tape |
| `film-rental-tape.png` | Rental tape (the new drawing) |
| `film-lobby-lightbox.png` | Lobby one-sheet (the new drawing) |
| `tv-tube-television.png` | Tube |

## Prompts

Each prompt is the shared style text, then the text for the layout.

### Shared style

```text
A flat design mockup for a 13.3 inch colour e-paper now-playing display, 4:3 landscape. Show the screen only: no device frame, no hands, no room, no perspective. The panel shows only six flat inks: black, white, red, yellow, green and blue. Use only these inks as flat fills: no gradients, no soft shadows, no grey (a fine black-and-white dot pattern may suggest dark grey). Type: a heavy extra-condensed grotesque in capitals for the headline (like Archivo Extra Condensed Black) and a semi-condensed bold grotesque for the other text (like Archivo Semi Condensed Bold). All text is large, crisp and spelled exactly as given. There is no bar along the bottom edge. The state and the service name are small, widely tracked capitals placed where they suit the design (for example on a sticker, a stamp, a label or a corner). All content is fictional. No real people, no real brands or logos.
```

For `with-bar/`, the end of the shared style text was:

```text
A black bar runs along the bottom edge with small widely tracked white capitals: the state at the left, the service name at the right.
```

and each layout text ended with "Bottom bar: STATE at the left, SERVICE at the right." in place of the sentence about the state and the service.

### Library book

```text
Audiobook theme "Library book". The book: THE LIGHTHOUSE KEEPER by Ada Marsh, read by Tom Reilly, HARBOUR TALES book 2. Its cover art is a misty autumn forest path with orange leaves. Show the book as a hardback library book lying flat, cover up, with a clear protective jacket, a library spine label "MAR" and a paper library pocket glued to the cover. A checkout card stands in the pocket. The card is printed with ruled lines and the words: THE LIGHTHOUSE KEEPER, WRITTEN BY Ada Marsh, READ BY Tom Reilly, HARBOUR TALES · No 2, and three red rubber-stamped due dates. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, where they suit the design. The ground is yellow.
```

### Paperback

```text
Audiobook theme "Paperback". The book: THE LIGHTHOUSE KEEPER by Ada Marsh, read by Tom Reilly, HARBOUR TALES book 2. Its cover art is a misty autumn forest path with orange leaves. Show the book as a well-read pocket paperback standing at a slight angle so its spine shows at the left edge, with creases on the spine, a small fictional publisher mark (a lighthouse in an oval) at the top of the spine and the series number 2 at the bottom of the spine, and a round price sticker on the cover. Beside the book, the title THE LIGHTHOUSE KEEPER in very large condensed capitals, then READ BY Tom Reilly and WRITTEN BY Ada Marsh under black rules. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, where they suit the design. The ground is white.
```

### Open book

```text
Audiobook theme "Open book". The book: THE LIGHTHOUSE KEEPER by Ada Marsh, read by Tom Reilly, HARBOUR TALES book 2. Its cover art is a misty autumn forest path with orange leaves. Show a hardback book lying open, seen straight from above. The left page shows the cover art as a full-page plate. The right page is a typeset title page: HARBOUR TALES · BOOK TWO at the top in small capitals, THE LIGHTHOUSE KEEPER very large in condensed capitals, a short rule, A NOVEL BY Ada Marsh, READ BY Tom Reilly, and a small lighthouse ornament. A red ribbon bookmark hangs from the top of the spine down over the bottom edge. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, where they suit the design. The ground is green.
```

### Off the shelf

```text
Audiobook theme "Off the shelf". The book: THE LIGHTHOUSE KEEPER by Ada Marsh, read by Tom Reilly, HARBOUR TALES book 2. Its cover art is a misty autumn forest path with orange leaves. Show one library shelf seen straight on as a flat graphic. Behind everything, the words OFF THE SHELF are very large in heavy black condensed capitals across the top of the ground, and the tops of the books overlap the lower part of the letters. A row of six hardback spines of other books stands on a thick black shelf board between two black bookends. The spines touch each other with no gaps, and each spine has a thick black outline with slightly rounded top corners. The spines differ in width, height and ink (yellow, red, white, green, black, blue), and each has its own title reading down it in large condensed capitals, one or two plain bands, and the author small in a box at the foot: SALT ROAD, N. Okoro; THE GLASS ORCHARD, J. Vance; NORTH OF NOWHERE, P. Lindqvist; A SHORT WINTER, M. Abara; THE CLOCKMAKERS, R. Tanaka; QUIET WATER, E. Duarte. There is no empty or blank book and no gap in the row. At the right, the book THE LIGHTHOUSE KEEPER stands in front of the row and the shelf, face-out and large, taller than the row, with a thick black outline: a white hardback seen from the front with a narrow strip of spine at its left edge, the title THE LIGHTHOUSE KEEPER very large in condensed capitals at the top, the cover art as a square picture under it, then WRITTEN BY ADA MARSH and READ BY TOM REILLY under black rules, and HARBOUR TALES · No 2 small. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, at the top corners. The ground is blue.
```

### Centre Label

```text
Music theme "Record and sleeve". The track: NEON AFTER RAIN by The Night Trams, from the album CITY LIGHTS. Next track: Last Bus Home. The album cover art is a rainy city street at night with neon signs and umbrellas. Show a vinyl LP half pulled out of its square cardboard sleeve, seen straight on as a flat graphic. The sleeve is at the left with the album cover art on its front and a thick black outline. The black record comes out of the right side of the sleeve, with fine concentric grooves drawn as thin lines, a highlight wedge, and a round paper centre label in one ink that reads NEON AFTER RAIN in condensed capitals, The Night Trams, CITY LIGHTS, SIDE A and 33 RPM around a small spindle hole. Above or beside it the track title NEON AFTER RAIN is very large in condensed capitals, with THE NIGHT TRAMS and NEXT: LAST BUS HOME under black rules. The ground is yellow. Show the state NOW PLAYING and the service SPOTIFY small, where they suit the design.
```

### Cassette and case

```text
Music theme "Cassette and case". The track: NEON AFTER RAIN by The Night Trams, from the album CITY LIGHTS. Next track: Last Bus Home. The album cover art is a rainy city street at night with neon signs and umbrellas. Show an open clear plastic cassette case at the left with the album cover as its folded paper insert (the J-card), the spine of the insert reading THE NIGHT TRAMS · CITY LIGHTS. At the right, the cassette out of its case, label side up: a black shell, two reels seen through the window, and a white paper label with SIDE A, NEON AFTER RAIN in condensed capitals, The Night Trams, and C90 in a corner. Above the cassette: the track title NEON AFTER RAIN very large, The Night Trams under it, and NEXT · Last Bus Home. Show the state NOW PLAYING and the service SPOTIFY small, where they suit the design. The ground is red.
```

### Mixtape

```text
Music theme "Mixtape". The track: NEON AFTER RAIN by The Night Trams, from the album CITY LIGHTS. Then: Last Bus Home, then Wet Pavements. The album cover art is a rainy city street at night with neon signs and umbrellas. Show the album cover at the left as a square. At the right, a cassette label side up with a hand-lettered paper label reading CITY LIGHTS · SIDE A. Under it, the unfolded paper insert of a mixtape with a ruled track list in blue pen-style letters: 1 Neon After Rain (marked with a red arrow as now playing), 2 Last Bus Home, 3 Wet Pavements. Show the state NOW PLAYING and the service SPOTIFY small, where they suit the design. The ground is white.
```

### Tape deck

```text
Music theme "Tape deck". The track: NEON AFTER RAIN by The Night Trams, from the album CITY LIGHTS. Next track: Last Bus Home. The album cover art is a rainy city street at night with neon signs and umbrellas. Show the front of an unbranded hi-fi cassette deck as a flat graphic: a tape door with a window, the cassette inside with its label reading NEON AFTER RAIN · The Night Trams, the two reels visible, a row of chunky transport keys under it (rewind, play, fast forward, stop) with the play key pressed down, and a small tape counter reading 017. The album cover is at the left of the deck as a square. The track title NEON AFTER RAIN is very large above the deck. Show the state NOW PLAYING and the service SPOTIFY small, where they suit the design. The ground is blue.
```

### On air

```text
Podcast theme "On air". The episode: MARKETS AT DAWN, episode 48 of the podcast THE SATURDAY STALL, from CORNER RADIO, released 12 December 2026. The show's square cover art is a market stall with crates of fruit under a striped awning at sunrise. Show a radio studio as a flat graphic: a wall light box sign reading ON AIR, lit in red, and a large classic broadcast microphone on a desk stand seen from the front. The show's cover art hangs beside it as a square framed picture. The episode title MARKETS AT DAWN is very large in condensed capitals, with THE SATURDAY STALL above it and EPISODE 48 · 12 DECEMBER 2026 under it. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, where they suit the design. The ground is blue.
```

### Archive tape

```text
Podcast theme "Archive tape". The episode: MARKETS AT DAWN, episode 48 of the podcast THE SATURDAY STALL, from CORNER RADIO, released 12 December 2026. The show's square cover art is a market stall with crates of fruit under a striped awning at sunrise. Show a reel-to-reel tape archive as a flat graphic, seen straight on: at the left, an open-reel tape spool with three round holes and tape wound on it; at the right, its square cardboard tape box with a typed archive label of ruled lines reading PROGRAMME: THE SATURDAY STALL, TITLE: MARKETS AT DAWN, No: 48, DATE: 12 DECEMBER 2026, PRODUCER: CORNER RADIO. The show's cover art is glued to the box as a square picture. The episode title MARKETS AT DAWN is very large in condensed capitals across the top. Show the state NOW LISTENING and the service AUDIOBOOKSHELF small, where they suit the design. The ground is blue.
```

### Rental tape

```text
Film theme "Rental tape". The film: THE LONG HARBOUR, 2023, rated 12A, 1 h 45 min. Its poster art is a lighthouse on a dark headland with a yellow beam of light across a blue night sky. Show a VHS video cassette and its cardboard rental sleeve as solid three-dimensional objects drawn in flat inks with hard-edged shading. The sleeve stands upright at the left, turned slightly so its front with the poster art and its narrow spine (reading THE LONG HARBOUR down it) are both visible, with a round BE KIND REWIND sticker and a rental price label. The black cassette lies flat in front of it at the right, seen in perspective from above and slightly from the front: the top face has two reel windows with white spools, ridges, and a white paper label reading THE LONG HARBOUR, 2023 · 1 h 45 min, T-120, SP; the front face is the hinged tape door, and one side face is visible with a spine label reading THE LONG HARBOUR. The film title THE LONG HARBOUR is very large in condensed capitals at the top right, with 2023 · RATED 12A · 1 H 45 MIN under it. Show the state NOW WATCHING and the service PLEX small, where they suit the design. The ground is blue.
```

### Lobby one-sheet

```text
Film theme "Lobby one-sheet". The film: THE LONG HARBOUR, 2023, rated 12A, 1 h 45 min. Its poster art is a lighthouse on a dark headland with a yellow beam of light across a blue night sky. Show a cinema lobby poster case as a solid three-dimensional object drawn in flat inks with hard-edged shading: a deep black lightbox frame hung on the wall, turned slightly so that its front and one side are visible, with a row of round yellow marquee bulbs around the poster and the poster art inside it. A small plate under the frame reads NOW SHOWING. Beside it, the film title THE LONG HARBOUR is very large in condensed capitals, with a billing block under it: 2023 · 1 H 45 MIN and a boxed rating 12A. Show the state NOW SHOWING and the service PLEX small, where they suit the design. The ground is red.
```

### Tube

```text
TV theme "Pick of the day". The episode: THE LONG NIGHT, series 2 episode 5 of the show MARLOW FEN, 2024, rated 15, 45 min. The show poster art is green hills under a yellow sun with dark mountains. Show a retro portable television set as a solid three-dimensional object drawn in flat inks with hard-edged shading, turned slightly so that its front and one side are visible: a rounded screen showing the poster art, two round dials and a speaker grille beside the screen, a telescopic aerial, and short feet. Beside it, the show name MARLOW FEN is very large in condensed capitals, with a yellow box under it reading PICK OF THE DAY · SERIES 2 · EPISODE 5 and the episode title The Long Night, then 2024 · 45 MIN and a boxed rating 15. Show the state NOW WATCHING and the service JELLYFIN small, where they suit the design. The ground is white with a red floor band.
```

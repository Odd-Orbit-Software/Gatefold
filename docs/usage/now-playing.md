# Now playing

When an account plays music, the frame shows the cover art, the title and
the artist. Audiobooks, podcasts, films and TV episodes have their own
layouts. Select the layouts in **Settings**. Each layout has a landscape
version and a portrait version.

A small panel (7.3" and smaller) has the same layouts. Each one has an
arrangement for the size of the panel. Refer to
[Music on a small panel](#music-on-a-small-panel) and to
[The other kinds on a small panel](#the-other-kinds-on-a-small-panel).
The other sections of this page are for the 13.3" panel.

## Music

Select a layout in **Settings → Now-playing layout**.

| Layout | What it shows |
|---|---|
| **Tour Bill** | A gig poster. The ground is one ink from the cover. The title is in very large capitals, and the artist is in a second ink. FROM, NEXT and THEN are in a list under the title. A black band at the foot shows the service. This is the default. |
| **Centre Label** | A record half out of its sleeve. The ground is one ink from the cover. The cover is on the sleeve. The record has grooves, a shine and a centre label with the title, the artist and the album. The title is very large at the right. The artist and the next track are under two rules. |
| **Riso Print** | Two inks on white. A frame in the second ink is a small distance out of register with the cover. The lines of the title change between the two inks. |
| **Standard** | The cover in the centre, on a dark blur of the cover. |
| **Cassette and case** | The cover is the card in a clear cassette case. The artist and the album are on the card and on its spine. The tape is out of the case, with the title on its label. A yellow stamp shows NOW PLAYING or PAUSED. A white stamp shows the service. |
| **Mixtape** | A home-made tape on white. The cover is at the left. The tape has a yellow label with the album. A sheet of ruled paper shows this track and the next two tracks. A round red stamp shows NOW PLAYING or PAUSED. A green stamp shows the service. |
| **Tape deck** | The front of a tape deck. The ground is one ink from the cover. The tape is behind the glass door, with the title and the artist on its label. The PLAY key is green while the track plays. The PAUSE key is yellow during a pause. |

![Tour Bill](../images/panel-music-tour-bill.jpg)

![Centre Label](../images/panel-music-centre-label.jpg)

![Riso Print](../images/panel-music-riso-print.jpg)

![Standard](../images/panel-music-standard.jpg)

![Cassette and case](../images/panel-music-cassette.jpg)

![Mixtape](../images/panel-music-mixtape.jpg)

![Tape deck](../images/panel-music-tape-deck.jpg)

In portrait, the layouts stack from top to bottom:

![Tour Bill in portrait](../images/panel-music-tour-bill-portrait.jpg)

### When the frame refreshes

- After a change of track, Gatefold waits 3 seconds before the refresh.
  When you skip several tracks quickly, only the last track goes to the
  panel.
- NEXT and THEN come from the queue of the service. Spotify and Jellyfin
  give the queue. Navidrome gives it only when the player saves its play
  queue. Plex does not give it.
- A pause shows the word PAUSED. A change to the next track alone does not
  cause a refresh.

**Change before the next track** is on by default. When the service gives
NEXT and the length of the track, Gatefold starts the refresh of the next
track before the current track ends. The next track is then on the frame
when it starts. If you skip or change the order, Gatefold does one more
refresh to correct the frame. Gatefold does not do this for a track shorter
than the refresh time plus 15 seconds.

### Album mode

Album mode is off by default. To use it, open **Settings → Now-playing
layout** and turn on **Album mode**.

When an album plays track after track, the frame shows the album. The album
name is the headline, with the artist of the album. The frame does not
refresh at each track. It refreshes when a track from a different album
starts.

![Album mode on Tour Bill: the album name is the headline](../images/panel-music-album-mode.jpg)

- Gatefold finds an album from two tracks of the same album: the current
  track and the next track in the queue, or the track before.
- Spotify gives the queue, so the first track already shows the album.
  Navidrome and Plex give no queue, and Jellyfin gives it only for some
  players. With no queue, the first track shows the track, and the second
  track shows the album.
- A playlist in shuffle still shows each track, because its tracks come
  from different albums.
- For a compilation, the frame shows the artist of the album, for example
  "Various Artists", when the service gives it.
- In album mode, the frame does not show NEXT and THEN.

### Music on a small panel

A small panel (7.3" and smaller) has the seven music layouts. Each one
has an arrangement for the size of the panel. Select a layout in
**Settings → Now-playing layout**.

| Layout | What it shows on a small panel |
|---|---|
| **Tour Bill** | A gig poster. The ground is one ink from the cover. The title is across the frame in very large capitals. The cover is below it, with the artist in a second ink. FROM (the album) and NEXT are rows beside the cover. A band at the foot shows the service, and PAUSED after you pause the player. This is the default. |
| **Centre Label** | A record half out of its sleeve, on one ink from the cover. The cover is on the sleeve. Two labels show the service and NOW PLAYING or PAUSED. PAUSED is on a solid label. The title is in very large capitals below the record, with the artist under a rule. NEXT is at the right of the record. |
| **Riso Print** | Two inks on white. A frame in the second ink is a small distance out of register with the cover. The service is at the top of the text. The lines of the title change between the two inks. The artist, the album and NEXT are below the title. |
| **Standard** | The cover on a dark blur of the cover. The title, the artist and the service are below it or beside it. It does not show the next track. |
| **Cassette and case** | The card of a cassette case, on one ink from the cover. The card has the cover, the artist and the album. Two labels show NOW PLAYING or PAUSED, and the service. The title is in large capitals, with NEXT below it. A cassette is below the text. |
| **Mixtape** | A home-made tape, on one ink from the cover. The cover and the title are at the left, with the artist after the word "by". A card of ruled paper shows the track that plays and the next two tracks as a numbered list. A red arrow shows the track that plays. The card also shows NOW PLAYING or PAUSED, and the service. |
| **Tape deck** | The cover and the title on one ink from the cover, above the keys of a tape deck. The keys are REWIND, PLAY, PAUSE, FORWARD and STOP. The PLAY key is green while the track plays. The PAUSE key is yellow after you pause the player. The artist, NEXT and the service are below the title. |

![Tour Bill, Centre Label, Riso Print and Standard on a 5.7" panel](../images/panel-small-music.jpg)

![Cassette and case, Mixtape and Tape deck on a 5.7" panel](../images/panel-small-tapes.jpg)

- In portrait, each layout shows the cover, the title, the artist, the
  service and PAUSED. Cassette and case, Mixtape and Tape deck also show
  the next track in portrait. On the 5.7" panel, the other layouts do not
  show the album and the next track in portrait. The 4" and 7.3" panels
  are taller: Tour Bill, Riso Print and Centre Label show the next track
  there when they have room.
- In portrait, Riso Print gives a long artist two lines before the
  artist loses letters.
- For a very long title, Riso Print removes smaller items before the
  title loses letters. The album goes away first.
- In Cassette and case, the cassette becomes smaller before NEXT goes
  away or the title loses letters.
- In Mixtape, the card shows the artist of each track only if all the
  tracks then have room. In portrait, the card shows fewer tracks if the
  cover would become too small.
- In Mixtape, all the tracks have one text size. A long title uses two
  lines of the card if a line is free. In portrait, the labels are on
  the line of the word MIXTAPE. If they have no room there, they are at
  the foot of the card.
- In Cassette and case and in Tape deck, an album with the same name as
  the artist shows one time. In Cassette and case, an album that is too
  long for the card does not show.
- Series mode and album mode work as on the 13.3" panel.
- The button action **Next now-playing layout** goes through the seven
  layouts while music plays.

### The other kinds on a small panel

A small panel has each layout for audiobooks, podcasts, films and TV
episodes, in an arrangement for its size. Select them in **Settings →
Audiobook and podcast layout** and in **Settings → Film and TV layout**.

| Layout | For | What it shows on a small panel |
|---|---|---|
| **Tube** | Films and TV episodes | A portable television with the picture on its screen, on a red floor. The name of the show or the film is in tall capitals beside it. A TV episode shows SERIES and EPISODE in a yellow box, with the episode title below it. A film shows the year, the runtime and the rating. Two labels on the floor show NOW WATCHING or PAUSED, and the service. This is the default. |
| **Listing** | Audiobooks and podcasts | A radio-guide listing. The cover is at the left. A slab of one ink from the cover shows the series and the part, or the show and the episode number. The title is in large capitals. READ BY and WRITTEN BY, or FROM and OUT, are under a rule. A black band at the foot shows AUDIOBOOK or PODCAST, and the service. This is the default for audiobooks. |
| **Admit One** | Podcasts | An admission ticket on one ink from the cover. The stub shows the episode number. If the show has no numbers, the stub shows the date. The main part shows the show art, the show and the episode title. A line at the foot shows PODCAST and the service. This is the default for podcasts. |
| **Lobby one-sheet** | Films and TV episodes | The poster in a black frame with a row of cinema lamps, on one ink from the poster. The lamps are yellow while the item plays. After you pause the player, they are white rings. A plate below the poster shows NOW SHOWING or PAUSED. The name is in large capitals, with the episode title and the facts below it. The service is on a black label. A wide picture is at the top left, with the name across the frame below it. |
| **Rental tape** | Films and TV episodes | The poster as the sleeve of a rental tape, on one ink from the poster. A yellow shop sticker on the sleeve shows the service. The name is in large capitals, with the episode title and the facts below it. A video tape is below the text. Its label shows NOW WATCHING, or PAUSED in red. A wide picture is at the top left, with the tape beside it and the text below it. |
| **Off the shelf** | Audiobooks | A shelf of books, on one ink from the cover. The title is across the top in very large capitals. The book that plays has its cover to the front. The other books are spines with titles from your library. Two labels show NOW LISTENING or PAUSED, and the service. The author is at the left of the labels. In portrait, the reader and the author are above the labels. |
| **Library book** | Audiobooks | The cover with a red DUE stamp below it, on one ink from the cover. The date on the stamp is decoration: it is one week after today. A white card shows the title, the series and the credits. Two labels show NOW LISTENING or PAUSED, and the service. |
| **Paperback** | Audiobooks | A paperback on white. The author is on a black band of the cover. A red disc shows the number of the book in its series. The title is in large capitals beside the book. READ BY and SERIES are rows between rules. Two labels show NOW LISTENING or PAUSED, and the service. |
| **Open book** | Audiobooks | An open book with a red ribbon, on one ink from the cover. The cover is on the left page. The right page shows the series, the title and the credits. In portrait, the book shows one page, with the cover above the title. Two labels below the book show NOW LISTENING or PAUSED, and the service. |
| **On air** | Podcasts | The show art above a studio sign, on one ink from the art. The sign shows ON AIR in red on yellow while the episode plays. After you pause the player, the sign shows PAUSED in white on black. The episode title is in large capitals, with the show, the episode number, the date and the service below it. |
| **Archive tape** | Podcasts | The episode title is across the top on white. An open-reel tape is behind a yellow card, on one ink from the art. The card shows the show art and the typed rows PROGRAMME, NUMBER and DATE. If the card is too small for three rows, one row with the name EPISODE shows the number and the date. A label shows NOW LISTENING or PAUSED, and a green label shows the service. |
| **Riso Print** | All four kinds | The music layout of this name. Two inks on white, with the cover or the poster in a frame that is a small distance out of register. The title is large and its lines change between the two inks. The author, the show or the facts are below the title. |
| **Standard** | All four kinds | The cover or the poster on a dark blur of the picture. The title, the author or the show, and the service are below it or beside it. |

![Tube, Listing and Admit One on a 5.7" panel](../images/panel-small-media.jpg)

![Lobby one-sheet, Rental tape, Off the shelf, Library book, Paperback, Open book, On air and Archive tape on a 5.7" panel](../images/panel-small-more.jpg)

- In portrait, the television, the cover or the stub is at the top, and
  the title is below it.
- The title is the most important item. For a long title, a layout
  removes smaller items before the title loses letters. In Listing, the
  second credit goes away first, then the first credit.
- A drawing becomes smaller before the title loses letters. Examples are
  the video tape of Rental tape and the spines of Off the shelf.
- A drawing also becomes smaller before a row goes away. For example,
  the show art of On air becomes smaller in portrait.
- If a label has no room, NOW LISTENING or NOW WATCHING goes away before
  the author or a typed row goes away. PAUSED always shows.
- In Open book, a long series shows only the number of the book. The
  series goes away before a credit goes away.
- A row of facts loses its last fact first. For example, a narrow frame
  shows "Series 2 · Episode 5" and not the year and the runtime.
- A credit that is too long for its place does not show as a part of a
  name. "Written by" becomes "by" first.
- In Off the shelf, a spine shows a title only if all the title has room.
- After you pause the player, the label, the sign, the plate or the foot
  line shows PAUSED.
- A panel with only four inks has no layout that needs a missing ink.
  Each layout uses the inks that the panel has.
- The button action **Next now-playing layout** goes through the layouts
  of the kind of item that plays.

## Audiobooks and podcasts

Select the layouts in **Settings → Audiobook and podcast layout**.

| Layout | For | What it shows |
|---|---|---|
| **Listing** | Audiobooks and podcasts | A radio-guide listing. The cover is at the left. A slab of one ink from the cover shows the series and the part, or the show and the episode number. The title is in very large capitals. Under it are READ BY and WRITTEN BY, or FROM and OUT. |
| **Off the shelf** | Audiobooks | The book is in front of a shelf of other books from your library. Each spine shows a title and the family name of its author. The words OFF THE SHELF are behind the row. The front of the book shows the title, the cover, the author, the reader and the series. |
| **Library book** | Audiobooks | A library book in a corner view. The label on its spine shows the first three letters of the family name of the author. A card on the cover shows the title, the author, the reader and the series. A red stamp on the card shows a due date and the service. |
| **Paperback** | Audiobooks | A paperback with its spine at the left. A sticker on the cover shows NOW LISTENING or PAUSED. A round sticker shows the number in the series. The title, READ BY, WRITTEN BY and the series are large at the right. |
| **Open book** | Audiobooks | The book is open at its title page, with a ribbon. The left page shows the cover. The right page shows the series, the title, the author and the reader. A label at the bottom right shows the state and the service. |
| **Admit One** | Podcasts | An admission ticket. The stub shows the episode number. If the show has no numbers, the stub shows the date. |
| **On air** | Podcasts | A studio light box with the words ON AIR, a microphone and the show art in a frame. Under them are the show, the title in very large capitals, and the episode number and the date. The light is on while the episode plays. |
| **Riso Print** | Audiobooks and podcasts | The music layout of this name. Two inks on white, with the cover in a frame that is a small distance out of register. The cover keeps its shape. The title is large. For a book, the author is below it, then the series and the reader. For an episode, the show is below it, then the number and the date. |
| **Standard** | Audiobooks and podcasts | The music layout of this name. The cover is in the centre on a dark blur of the cover, and it keeps its shape. The title and the author, or the show, are below it. |
| **Archive tape** | Podcasts | An open-reel tape and its box. The title is in very large capitals across the top. A typed label on the box shows the show, the title, the episode number, the date and the publisher. The show art is on the box. |

![An audiobook in the Listing layout](../images/panel-audiobook-listing.jpg)

![An audiobook in the Off the shelf layout](../images/panel-audiobook-shelf.jpg)

![An audiobook in the Library book layout](../images/panel-audiobook-library.jpg)

![An audiobook in the Paperback layout](../images/panel-audiobook-paperback.jpg)

![An audiobook in the Open book layout](../images/panel-audiobook-open-book.jpg)

![A podcast episode in the Admit One layout](../images/panel-podcast-ticket.jpg)

![A podcast episode in the On air layout](../images/panel-podcast-on-air.jpg)

![A podcast episode in the Archive tape layout](../images/panel-podcast-archive-tape.jpg)

- The default for audiobooks is Listing. The default for podcasts is
  Admit One.
- The frame shows only the credits that the service gives. Audiobookshelf
  gives the narrator, the series and the episode number.
- A pause shows the word PAUSED.
- Library book, Paperback and Open book do not cut or stretch the cover.
  A cover with the shape of a book fills the front of the book. A square
  cover keeps its shape. Library book shows it as a plate on a cloth
  binding. Paperback shows it above a band with the title.
- In On air, a pause puts the light out. In Archive tape, a row of the
  label is empty if the service does not give its data.
- For Off the shelf, the frame reads other titles from the library of
  the book, in random order. It reads them one time for each book.
  Audiobookshelf and Jellyfin give this list. If there is no list, the
  spines show bands and no text.
- The due date on the library card is decoration. It is one week after
  the day when the frame draws the scene.
- If an item has no cover art, the frame prints its title on a field of
  colour in place of the art. The music layouts show a record.
- Gatefold does not start the refresh of the next item early for
  audiobooks and podcasts.

## Films and TV

Select the layouts in **Settings → Film and TV layout**. Films have one
layout and TV episodes have a different one, so you can have a poster
for films and the television for TV. Three layouts show an object in
perspective. Riso Print and Standard are flat, and they are the same as
the music layouts with those names. Lobby one-sheet and
Rental tape show the full poster. For a TV episode, the poster is the
poster of the series. Tube shows a wide picture when Jellyfin
or Plex has one.

| Layout | What it shows |
|---|---|
| **Tube** | A portable television on a red floor, drawn as a solid object. Its screen shows a wide picture: a frame of the episode, or the backdrop of the film. The television becomes wider to fit that picture. If the server has no wide picture, the screen shows the middle of the poster. The title is very large beside the television. For an episode, a yellow box shows the series and the episode, and the episode title is below it. The last line shows the year and the runtime, with the rating in a red box. Two labels in the top corner show NOW WATCHING or PAUSED and the service. This is the default. |
| **Lobby one-sheet** | The poster in a cinema lightbox with a row of yellow bulbs, drawn as a solid object. The wall behind it has one ink from the poster, and the floor is a band of a second ink. A plate under the lightbox shows NOW SHOWING or PAUSED. The title is very large on a white panel beside it. For an episode, the series, the episode and its title are under the headline. The line below shows the year and the runtime, with the rating in a box. A chip in the top corner shows the service. |
| **Riso Print** | The music layout of this name. Two inks on white, with the poster in a frame that is a small distance out of register. The film or the show is large. For a film, the year and the runtime are below it, then the rating. For an episode, the episode title is below it, then the series, the episode, the year and the runtime. |
| **Standard** | The music layout of this name. The poster is in the centre on a dark blur of the poster. The film or the show is below it, then the year and the runtime, or the episode title. |
| **Rental tape** | A VHS tape and its sleeve, drawn as solid objects. The sleeve stands at the left. The poster is its front, with the VHS and Hi-Fi marks and a BE KIND REWIND sticker. The spine shows the title and a price sticker. The tape lies in front of the sleeve, with its reels in the windows. The label on the tape shows the episode and its title, or the film with its year and runtime. The title is large at the top. The line under it shows the series and the episode, the year, the rating and the runtime. A tag at the top shows the service. A sticker at the bottom shows NOW WATCHING or PAUSED. |

![A TV episode in the Tube layout](../images/panel-tv-tube.jpg)

![A TV episode in the Lobby one-sheet layout](../images/panel-tv-one-sheet.jpg)

![A film in the Rental tape layout](../images/panel-film-rental.jpg)

- The frame shows only the values that Jellyfin or Plex gives.
- **Series mode** is off by default. Turn it on in **Settings → Film and TV
  layout**. For a TV show, the frame then shows the show and its series
  number, for example "SERIES 2", and not each episode. It refreshes only
  at a new series or a new show. Films do not change.
- The frame does not show the time when the film ends. A pause would make
  that time wrong, and a correction would cost one more refresh.
- A pause shows the word PAUSED.

## Refresh speed

An e-paper refresh takes some seconds. Set the speed in **Settings →
Refresh speed**. The speeds have the names of record speeds:

| Speed | Panel speed | Result |
|---|---|---|
| 33⅓ | NORMAL | Best colour. About 26 s. |
| 45 | MEDIUM | Balanced. About 23 s. |
| 78 | FAST | Fastest. About 14 s, with less colour. |

The times are for a panel that was idle for more than a minute. A panel
that refreshed less than 20 seconds before is faster.

There are four speed settings: photos, music, audiobooks and podcasts, and
films and TV. Music changes most often, so its default is 78. The others
change less often, so their default is 33⅓, for the best colour.

![The Refresh speed group in Settings](../images/ui-settings-speed.png)

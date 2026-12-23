# Changelog

## 1.6.0

Gatefold can use the smaller Inky Impression panels. We tested the 5.7"
panel with 7 colours: the service shows photos, now playing and the
address screen on it. The two 4" panels and the two 7.3" panels have
drivers, but nobody tested them on a panel. A small panel has each
now-playing layout of the 13.3" panel, in an arrangement for its size.

- **New driver.** The UC8159 driver is for the Inky Impression 5.7"
  (600 × 448) and the first Inky Impression 4" (640 × 400). We tested it on a
  5.7" panel. We do not have a 4" panel: for that size, the driver sends
  the same bytes as Pimoroni's driver, and that is the only check.
- **Three more drivers, not tested on a panel.** `Ac073tc1a` is for the
  first Inky Impression 7.3" (7 colours). `E6xx` is for the Inky
  Impression 4.0" and 7.3" with Spectra 6 (E640 and E673), with three
  speeds. Each one sends the same bytes as Pimoroni's driver: that is
  the only check. Their busy waits follow the busy line. If the panel
  does not use the line, they wait for the fixed time of Pimoroni's
  driver and add a warning. The refresh times of these panels in the web
  UI are not measured.
- **The busy line of the UC8159.** The driver waits until the panel completes a
  refresh. On the 5.7" panel, a refresh takes 39 s. Pimoroni's driver
  stops after 32 s.
- **Orange.** The 7-colour panels have orange. Frames and frame files
  keep their codes, so Gatefold does not process the photos of a 13.3"
  panel again.
- **Panel selection.** Gatefold reads the EEPROM of the HAT and selects
  the driver, the pins and the buttons for that panel. On the small
  panels, button C is BCM 16.
- **Commands.** `gatefold panel list` prints the panel models. `panel
  test`, `photo show` and `serve` have a new option, `--panel MODEL`. With
  `--simulator`, it selects the size and the colours of the picture.
  `panel test --pattern bands` shows one band for each colour of the
  panel. A white square is in the top-left corner and a red square is in
  the bottom-right corner.
- **Standard for small panels.** A small panel is a panel with a long
  side of less than 1200 pixels. It shows the cover, the title, the artist
  and the state (the service, or PAUSED and the service) on a dark blur of
  the cover. It does not show the next track. Films, TV episodes,
  audiobooks and podcasts always use this layout on a small panel: their
  layout settings have no effect there.
  - On a 4:3 panel and in portrait, the cover is above the text. A long
    title gets two lines of almost the same width.
  - On a wider panel (3:2 and wider) in landscape, the cover is at the
    left. The text is at the bottom of the column beside it.
  - Each size is a part of the short side of the panel, with a lower
    limit in millimetres. On the 5.7" panel, the title is 31 px (6.0 mm),
    the artist is 23 px and the state line is 18 px (3.5 mm).
  - The ground becomes black where the text starts. PAUSED is bold and the
    service has the text weight. A long service name gets less letter
    space before it gets "…".
- **Tour Bill, Centre Label and Riso Print for small panels.** Each one
  keeps the idea of its 13.3" layout in a new arrangement for the size.
  - Tour Bill: the title is across the full width in very large capitals
    on one ink from the cover. The cover is below it, with the artist in
    a second ink. FROM and NEXT are rows beside the cover. Their form
    comes from the panel size, not from the text. A band at the foot has
    the service and PAUSED.
  - Centre Label: a record half out of its sleeve on one ink of the
    cover. The service and the state are on two labels: NOW PLAYING has
    an outline and PAUSED has a solid field. The title is below the
    record at the right, with a rule and the artist under it.
  - Riso Print: white paper, a frame out of register with the cover, and
    a title with one ink to a line. The artist, the album and NEXT are in
    the same column. A long title loses the album, then some size, then
    NEXT, before it gets "…". Yellow is the second ink only if the cover
    has yellow.
  - In portrait, the three layouts show the cover, the title, the
    artist, the service and the state. The 4" and 7.3" panels are tall
    in portrait, so they also show the next track when they have room.
  - The button action **Next now-playing layout** goes through the four
    layouts of a small panel. It has no effect there for an audiobook, a
    podcast, a film or a TV episode.
- **Tube, Listing and Admit One for small panels.** Films, TV episodes,
  audiobooks and podcasts have their default layouts on a small panel.
  Before, a small panel showed Standard for these kinds. Each layout
  keeps the idea of its 13.3" layout in a new arrangement for the size.
  - Tube (films and TV): a portable television on a red floor, with the
    picture on its screen. The name is in tall capitals beside it. A TV
    episode shows SERIES and EPISODE in a yellow box and the episode
    title. A film shows the year, the runtime and the rating. Two labels
    on the floor show the state and the service.
  - Listing (audiobooks and podcasts): the cover is at the left. A slab
    of one ink from the cover shows the series and the part, or the show
    and the episode number. The title is large. The credits are under a
    rule. A black band at the foot shows the kind of item and the
    service.
  - Admit One (podcasts): an admission ticket on one ink from the cover.
    The stub shows the episode number, or the date. The main part shows
    the show art, the show and the episode title.
  - The title is the most important item. A credit or a row goes away
    before the title loses letters. The service name keeps its letters.
  - Settings shows the groups "Audiobook and podcast layout" and "Film
    and TV layout" on a small panel, with the layouts that the panel
    has. The button action "Next now-playing layout" goes through these
    layouts.
  - API: `panel` in `/api/v1/state` has `video_layouts`,
    `audiobook_layouts` and `podcast_layouts`.
- **The other eleven layouts for small panels.** A small panel now has
  each layout of the 13.3" panel. Before, it showed Standard for these
  layouts. The 13.3" layouts are objects in perspective with small text
  on them. On a small panel, each layout keeps its idea and is flat.
  - Cassette and case (music): the cover is the card of a cassette case,
    with the artist and the album. The title and NEXT are beside it,
    above a cassette.
  - Mixtape (music): the cover and the title, and a card of ruled paper
    with the queue as a numbered track list.
  - Tape deck (music): the cover and the title above the five keys of a
    deck. The PLAY key is green, or the PAUSE key is yellow.
  - Lobby one-sheet (films and TV): the poster in a frame of cinema
    lamps, with NOW SHOWING or PAUSED on a plate. The lamps are yellow
    when the item plays.
  - Rental tape (films and TV): the poster is the sleeve, with the
    service on a shop sticker. A video tape has the state on its label.
  - Off the shelf (audiobooks): the title is across the top. The book
    has its cover to the front, on a shelf of other books of the
    library.
  - Library book (audiobooks): the cover, a red DUE stamp, and a card
    with the title and the credits.
  - Paperback (audiobooks): the book with the author on its cover and
    the number of the book on a red disc. The title and the credits are
    beside it.
  - Open book (audiobooks): the cover on the left page. The series, the
    title and the credits are on the right page.
  - On air (podcasts): the show art above a studio sign. The sign shows
    ON AIR or PAUSED.
  - Archive tape (podcasts): the title across the top, and an open reel
    behind a card with the show, the number and the date.
  - Riso Print now draws films, TV episodes, audiobooks and podcasts on
    a small panel. A row of facts loses its last fact first: a fact does
    not show as a part.
  - A drawing becomes smaller before a row goes away, and a row goes
    away before the title loses letters. A name that is too long for its
    place gets a shorter form ("by" for "Written by", a short month). If
    no form has room, the item does not show.
  - A usual state (NOW LISTENING, NOW PLAYING) goes away before an
    author or a typed row goes away. PAUSED always shows.
  - A 16:9 picture in landscape gives Lobby one-sheet and Rental tape a
    different arrangement. The picture is at the top left, and the name
    is across the frame below it.
  - In Archive tape, a card can be too small for three typed rows. It
    then shows the number and the date in one row with the name EPISODE.
  - In Mixtape, all the tracks have one text size, and a long title uses
    two lines of the card if a line is free.
  - In portrait, Cassette and case and Tape deck show the next track.
    The cover and the cassette become smaller for it.
  - In Open book, the series goes away before a credit goes away. In
    portrait, the cover becomes smaller first.
  - In portrait, Riso Print gives a long artist or a long episode title
    two lines.
  - Settings shows each layout on a small panel, with a drawing and a
    description of the small arrangement. The four layout lists in
    `/api/v1/state` have all the values for a small panel.
- **The address screen on a small panel.** It has smaller text and a
  shorter help text. The address is always on one line with no "…". The
  code uses the room that the text does not use.
- **Text.** A line does not break at a no-break space.
- **Web UI.** The pictures of the frame and the crop window have the shape
  of the panel. On a panel with one speed, Settings does not show
  **Refresh speed**. On a small panel, a layout with a different
  arrangement has its own drawing and its own description in the layout
  pickers. The text says "seven" for the
  inks of a 7-colour panel. The names of the layouts are on one line
  across a row of cards.
- **API.** `panel.refresh_times` in `/api/v1/state` has one entry for
  each speed that the panel has. The 13.3" panel still has three.
  `panel.colours` is the number of inks. `panel.small` is `true` for a
  small panel. `panel.music_layouts` has the music layouts that the panel
  has.
- **Fix: an upload of many photos.** The limit of 50 MB was for one
  request, not for one file. An upload of many photos stopped when the
  request went above the limit, and only the first photos went into the
  crate. LibreWolf and Firefox then sent the request again, a maximum of
  10 times. On the 5.7" Pi, one upload gave 10 copies of the first 6
  photos. These are the changes:
  - The limit of 50 MB is for each file. A request has no limit.
  - The web UI sends each photo in its own request.
  - Gatefold does not add a file that is already in the crate. It
    compares the SHA-256 of the files. Thus a request that a browser
    sends again does not make copies.
  - The answer to `POST /api/v1/photos` has a `duplicate` field for each
    photo. The status is `200` when all the files are already in the
    crate. The message in the web UI gives the number of new photos.
  - The log has a line for each upload, with the number of files, new
    photos and duplicates. It has a warning when an upload stops.
  - When an upload stops, the part of the file on the disk goes away.
- **Fix: a pink cover was a white square.** On the 13.3" panel, the
  Pimoroni colour method shows a light pink, a magenta or a cyan area as
  flat white. A cover with pink art on a pink ground thus had no picture.
  **Auto** now measures this fault for each cover and each photo. If the
  fault is in 15 % or more of the picture, Auto uses the Gatefold
  method. The Gatefold method shows the pink as red, blue and white dots.
  The result is darker and more purple than the cover, because the panel
  has no magenta ink. If you selected **Pimoroni**, your selection stays. Gatefold does
  not prepare the photos in the crate again for this fix. To prepare a
  photo again, select a method on its page. The page of a photo tells you
  when Auto selected Gatefold for this reason.
- **Fix: the tape hid NEXT in Cassette and case.** On the 13.3" panel
  in landscape, the text column had no limit for its height. A title of
  two lines with an artist of two lines moved NEXT down, and the tape hid
  the lower part of it. The owner saw this for "Frost Is All Over". The
  column now has a limit. A long artist goes on one line, not more than
  15 % smaller, if the title is then larger. If the block is still too
  high, the title becomes smaller. If the title then loses letters, the
  artist gets one line at a smaller size, and then NEXT goes away. These
  two steps apply only if they show the full title. A track that fitted
  shows as before.

Checks on the desktop (simulator, no panel):

- `cargo fmt`, clippy and the tests pass.
- The transcript test compares the UC8159 driver with Pimoroni `inky`
  2.8.0 for the two sizes. Each pin change, each SPI write and each reset
  sleep is the same.
- The transcript test does the same for the AC073TC1A, and for the three
  speeds of the E640 and of the E673. For the E640, this includes the
  turned frame.
- The simulator draws the bands for the 5.7" and the 13.3" profiles.
- The tests draw Standard for the five small panels. They draw the two
  orientations, with and without a cover. A test makes sure that no text
  is smaller than 3 mm. A second test makes sure that "PAUSED" and
  "AUDIOBOOKSHELF" fit on each panel.
- We looked at pictures of Standard and of the address screen for the
  small panels. The pictures had a long title, a long service name and a
  paused player.
- The impeccable finish review gave eight fixes for the panel layouts and
  the web UI. A second review found them complete and gave one more fix: on
  the 4" and 7.3" panels, the title was on coloured dots. All the fixes
  are in this version. A test makes sure that the area below the cover
  has only black and white.
- The service ran in the simulator as a 5.7" panel. It prepared three
  photos. Screenshots of the web UI at 1280 and 390 pixels show the new
  shapes and the Settings page without the speeds and the layouts.

Checks of Tour Bill, Centre Label and Riso Print for small panels
(2026-12-22). All of them are desktop checks. No real panel showed these
layouts:

- `cargo fmt`, clippy and the tests pass. The tests draw the three
  layouts for the five small panels in the two orientations. They make
  sure of these items:
  - Long texts stay out of the margin.
  - A usual title and a long Riso Print title keep all their letters.
  - The two labels of Centre Label fit in portrait.
  - The rows of Tour Bill have one form for each panel.
  - The 600 × 400 Tour Bill shows the last word of a usual album.
  - Centre Label has no hole in portrait.
  - The second ink of Riso Print shows on white.
- We looked at pictures of the three layouts for the five small panels,
  in the two orientations. The four scenes were: short texts, long texts
  with a paused player, no next track, and no cover.
- The service ran in the simulator as a 5.7" panel. `/api/v1/state` gave
  the four music layouts. Screenshots of the Settings page at 1280 and
  390 pixels show four cards with the small drawings.
- The first impeccable finish review gave five fixes. The second review
  gave two more fixes. Centre Label had a hole in portrait with no next
  track. The 600 × 400 Tour Bill showed a usual album with "…". All the
  fixes are in this version. A third review found the two fixes complete,
  with no new fault.
- The cross-build for the Pi completes.

Checks of the pink cover fix (2026-12-22):

- Desktop: a test dithers a flat field of the pink (223, 142, 218) with
  the inks of the 13.3" panel. The Pimoroni method gives more than 90 %
  white, the measured loss is more than 0.9, and the Gatefold method
  gives red and blue dots. A second test gives no loss for nine usual
  colours. A third test draws a scene with a pink cover: Auto gives red
  ink in the cover, and Pimoroni does not.
- Desktop: the cover of the track that showed the fault is a public
  cover. With the Pimoroni method, 98 % of its pixels were white. With
  the new Auto rule, the picture of Tour Bill for the 13.3" panel shows
  the art.
- On the Pi with the 13.3" panel: we read the log only. That Pi has
  version 1.5.0, and its log has no warning about the cover. This
  version did not run there.

Checks of the Cassette and case fix (2026-12-22 and 2026-12-23), all on
the desktop:

- A test fits the text column for six titles and three artists, with
  and without a next track. Two columns are those of the 13.3" panel:
  812 × 402 in landscape and 556 × 728 in portrait. A third column of
  700 × 340 is smaller than those of the panel. The block is never
  higher than its column. A second test makes sure that a usual track keeps its title
  size, its artist line and NEXT.
- We made a title of three lines with an artist of two lines. With the
  rule before the fix, its block was 31 px higher than the column in
  landscape. NEXT was then near the tape. We looked at the picture before
  and after the fix.
- A usual track gives the same pixels as before the fix, in the two
  orientations. The long track gives the same pixels in portrait.
- A third test makes sure that a title that is too long for the column
  keeps the artist of two lines and NEXT.
- The first impeccable finish review found no fault in the picture and
  gave one fix for the steps. The fix is in this version.
- The owner sent a photo of the 13.3" panel (2026-12-23): "Frost Is All
  Over" by "The Mary Wallopers, Radie Peat", next "Crowns Of England".
  The tape hid the lower part of NEXT. The render with the code of 1.5.0
  shows the same picture: the block is 448 px high in a column of 402 px.
  With the fix, the block is 374 px high. The title keeps its size
  (152 px), the artist is on one line (60 px, not 66 px), and NEXT is
  above the tape. A fourth test makes sure of this for that track.
- The portrait picture of that track has the same pixels as before the
  fix.
- A fifth test makes sure that a track that fitted keeps its artist of
  two lines.
- The second impeccable finish review (2026-12-23) passed the fix. It
  gave no fix that is necessary. It gave two notes that stay open. An
  artist that is too long for one line keeps two lines, and the title is
  then smaller. For an artist of 33 letters, the title has 118 px, not
  152 px. A title that ends with "…" gets the rules of a title that lost
  letters.

Checks of Tube, Listing and Admit One for small panels (2026-12-23),
all on the desktop:

- The tests draw the three layouts for the five small panels, in the two
  orientations, with and without a picture, playing and paused.
- The tests make sure of these points for each small panel:
  - The television, its aerial and the labels of Tube have their room in
    landscape.
  - A usual name in Tube keeps all its letters. A very long name keeps
    them with more lines.
  - A long episode title in Tube gets two lines before it gets the
    smallest size.
  - A usual title and a long title in the Listing keep all their
    letters. The title and the credits are not higher than their column.
  - A title with one credit uses the room of its column.
  - The slab of the Listing keeps the number of the part.
  - The foot band keeps all the letters of AUDIOBOOKSHELF, and PAUSED.
  - The show in Admit One is smaller than the episode title.
  - A title on a set number of lines fits in its width and its height.
  - The stub of Admit One shows the number, the date, or ADMIT ONE.
- The tests of the settings make sure that a small panel shows Standard
  for a layout that it does not have. They also make sure that the
  button action goes through the layouts of the panel.
- We looked at pictures of the three layouts for four small panels
  (600 × 448, 640 × 400, 600 × 400 and 800 × 480), in the two
  orientations. The five scenes were: usual texts, long texts, a paused
  player, few fields, and no picture. We also looked at Tube with a 16:9
  still.
- The service ran in the simulator as a 5.7" panel. `/api/v1/state` gave
  `video_layouts`, `audiobook_layouts` and `podcast_layouts`.
  Screenshots of the Settings page at 1280 and 390 pixels show the two
  groups with the layouts of the panel.
- The first impeccable finish review gave three fixes. A long episode
  title in Tube was small before it got a second line. The show in Admit
  One was as large as the episode title. The Listing on the 7.3" panel
  had a hole with one credit. All three fixes are in this version.
- The second review found two of the fixes complete and gave two more
  fixes. Admit One had a hole beside the show art on the 4" and 7.3"
  panels. A short title in the Listing had room for one more line. The
  two fixes are in this version, each with a test.
- The third review passed the two fixes and found no new fault. The
  Tube pictures had the same pixels as in the second review. Its notes
  that stay open are in the surface brief.
- After the third review, one rule of the Listing changed, from a note
  of that review. A title that gets more than four lines must keep 95 %
  of its size. One picture changed: the long podcast title on the 7.3"
  panel in landscape. No review saw that picture.
- `sh scripts/check.sh` completes with no error. The cross-build for
  the Pi completes.

Checks of the other eleven layouts for small panels (2026-12-23), all
on the desktop:

- New tests draw each of the eleven layouts on the six small panel
  profiles, in the two orientations. They use the faults that we found
  in earlier layouts as their scenes:
  - "Frost Is All Over" with two artists, NEXT and a paused player. On
    the 13.3" panel, the tape hid NEXT in Cassette and case.
  - "Cod Liver Oil & the Orange Juice" with a pink cover, and an album
    with the name of the artist.
  - A title of twelve words with a long artist, "YouTube Music" and a
    paused player.
  - An item with no artist, no album and no next track.
  - A book with a long series and a long author.
  - A book or an episode with no series, no number and no date.
  - A long episode title, a long film title and a 16:9 still.
- For each scene, the tests make sure of these conditions:
  - Each text has the smallest real size or more.
  - Each text is on the panel.
  - No text is on a different text or on a drawing.
  - A usual title has all its letters.
  - PAUSED shows after a pause. The service has all its letters.
  - The frame has only the inks of the panel, with and without a
    picture.
- More tests make sure of these points:
  - The cassette does not hide NEXT, on each small panel.
  - An album with the name of the artist shows one time.
  - The deck has green in its keys when the track plays, and yellow
    after a pause.
  - The mixtape lists the tracks in their sequence, with their numbers.
  - The studio sign, the plate and the tape label show the state.
  - The show is smaller than the episode title in On air and Archive
    tape.
  - The number of the book stays when the series is too long.
  - The stamp of Library book shows the date.
  - A row of facts loses complete facts.
  - Each layout of each kind gives a different picture on each small
    panel. Thus no layout is a second name for Standard.
  - The card of Archive tape shows the show, the number and the date in
    the two orientations.
  - Off the shelf shows the author in landscape, with and without a
    pause.
  - The tracks of Mixtape have one text size.
  - A 16:9 picture in landscape has the name below it, and it is wider
    than a third of the frame.
  - Open book shows the author and the number of the book in the two
    orientations.
  - Cassette and case and Tape deck show NEXT in portrait.
  - The card of Archive tape keeps the number and the date after a
    pause.
- The tests found two faults, and the fixes are in this version. On the
  640 × 400 panel, NEXT went away in Cassette and case while the
  cassette kept its size. In Archive tape, the words of the card were
  1 pixel smaller than the smallest text size.
- The tests of the settings now make sure that a small panel has each
  layout, and that the button action goes through all of them.
- We looked at pictures of the eleven layouts for four small panels, in
  the two orientations, with the scenes of the tests. The panels were
  600 × 448, 640 × 400, 600 × 400 and 800 × 480. We also looked at Riso
  Print with a book, a podcast, a film and a TV episode on two panels.
- The service ran in the simulator as a 5.7" panel. `/api/v1/state` gave
  7 music layouts, 5 film and TV layouts, 7 audiobook layouts and 6
  podcast layouts. Screenshots of the Settings page at 1280 and 390
  pixels show the pickers with the new drawings, with no error in the
  browser console.
- The 13.3" layouts did not change. We drew 64 pictures of the 13.3"
  panel with the build before this change and with this build. They
  were music, films, TV, audiobooks and podcasts, with usual texts and
  with long texts. Each picture had the same bytes. After this
  comparison, only the source files for small panels changed.
- The impeccable finish reviewer looked at the pictures two times.
  - Review 1 gave "ship with fixes", with eight fixes. They were for
    these items: Archive tape, Paperback, a 16:9 picture in landscape,
    and rows that went away while a drawing kept its size. They were
    also for a lost author, Mixtape, and Riso Print with other kinds.
    One more was for a name that showed two times or as a part. All
    eight are in this version.
  - Review 2 gave "ship with fixes", with five fixes. They were for the
    credits of Open book and for NEXT in portrait in two music layouts.
    One was for Archive tape after a pause on the 640 × 400 panel. Two
    were for the labels of Mixtape in portrait and for a long episode
    title in Riso Print in portrait. All five are in this version. The first
    three have a test each.
  - The reviewer did not look at the pictures after the fixes of
    review 2. We looked at them.
  - These notes of the reviews stay open:
    - Library book loses the series row on the 4" panels when the title
      is large.
    - Open book in portrait shows one page.
    - Tape deck has no tape window.
    - Riso Print shows the date of a podcast as "2026-12-18". It shows
      the rating of a film alone on a line.
    - Mixtape cuts a very long title in the middle of a word.
    - In Cassette and case in landscape, the cassette is small on the
      4" panels.
- `sh scripts/check.sh` completes with no error: 227 tests pass.
- The build for the Pi (`scripts/build-pi.sh`, aarch64) completes with
  no error.

Checks on the Pi with the 13.3" panel (2026-12-23), with the build of
Tube, Listing and Admit One (not the eleven layouts above):

- `panel info` read the EEPROM (variant 21) and selected the 13.3"
  profile.
- The service started and found the panel. The web UI gave an answer.
- The first refresh of a photo was complete in 27.4 s, with no warning
  in the log. The setup was 0.3 s, the transfer 0.8 s and the refresh
  25.9 s.
- Nobody looked at the panel during this check.

Checks on the Pi with the 5.7" panel (2026-12-23), with the build of
Tube, Listing and Admit One (not the eleven layouts above):

- The service started with that build and found the panel. The web UI
  gave an answer.
- We did not look at these layouts on the panel.

Checks on the Pi with the 5.7" panel (2026-12-23), with the build that
has the eleven layouts above:

- The binary of the build for the Pi became the service. The service
  started and found the panel.
- The owner looked at the layouts on the panel and accepted them. We do
  not have a record of the layouts and the orientations that the owner
  looked at.

The eleven layouts above did not run on the Pi with the 13.3" panel.

Checks on the Pi with the 5.7" panel (2026-12-22):

- `panel info` reads the EEPROM (variant 14) and selects the 5.7"
  profile.
- `panel test` and `photo show` completed six refreshes with no warning:
  38.85 s or 38.86 s five times, and 33.91 s one time.
- The owner pushed the four buttons: A = 5, B = 6, C = 16, D = 24.
- The Pimoroni-method dither with seven colours gives the same pixels as
  Pillow 13.0.0 on a 600 × 448 colour chart.
- The owner looked at a colour chart on the panel: the colours look
  good.
- The service ran on the Pi. It showed a photo (39.5 s) and then, after
  the API call for button A, the address screen (39.5 s). After
  5 minutes, the address screen closed and the photo came back (39.7 s).
  The log has no warning.
- The final picture of Standard, with a long title and a paused player,
  went to the panel with `photo show --dither nearest` (38.87 s). This
  method does not change a picture that has only the panel colours.
  The owner looked at it on the panel: it looks good.
- After that check, the last review fix moved the position where the
  ground becomes black. On the 5.7" panel in landscape, it moved from
  75 % to 67 % of the height. The final picture went to the panel
  (38.85 s). The owner did not look at this picture before this entry.

Checks of the upload fix (2026-12-22):

- Desktop, before the fix: one `curl` request with 12 photos (61 MB) got
  the answer `400` after the first photos went into the crate.
- Desktop: the tests upload the same file two times. The second upload
  adds nothing and its answer has the first photo. A test of the store
  finds a file of a photo that has no saved SHA-256. A test sends one
  request of 71 MB with 4 files, and one file that is too large.
- Desktop: in the simulator, four uploads with some of the same files
  gave 4 photos. The web UI showed the applicable message for each upload,
  and the log had a line for each upload. The impeccable finish review
  gave one fix for the text of a message. The fix is in this version.
- On the Pi: LibreWolf 150 sent 12 photos (61 MB) to a temporary instance
  with this version. It made 12 requests, and the crate had 12 photos.
- On the Pi, before the fix: uploads of 6 photos (31 MB) from `curl`,
  Chromium, Firefox 162 and LibreWolf 150 did not show the fault. They
  were below the limit.

Not checked:

- An upload of many photos from the browser of the owner, with the fix.
- The 13.3" panel with this version. This includes the pink cover on the
  panel.
- Tour Bill, Centre Label and Riso Print on a real panel, and the picker
  and the button with these layouts on the Pi.
- The limit of 0.15 for the colour loss, with photos on a panel.
- A real player on the 5.7" panel.
- A push of a side button while the service runs on the 5.7" panel.
- The two 4" panels and the two 7.3" panels: nobody tested them on a
  panel.

## 1.5.0

Off the shelf, the audiobook layout, has a new drawing. The book that
plays is in front of a shelf of other books from your library, and each
spine shows a title and its author. The words OFF THE SHELF are behind
the books. The ground has the main colour of the cover. Audiobookshelf
and Jellyfin give the other titles. For a different service, the spines
show bands only.

Centre Label, the music layout with the record, also has a new drawing.
The record is half out of its sleeve, with grooves, a shine and a plain
band around the label. The title is very large beside it. The artist and
the next track are under two rules.

Rental tape, the film and TV layout with the VHS tape, also has a new
drawing. The sleeve and the tape are solid objects now. The sleeve
stands at the left, with the poster on its front and the title on its
spine. The tape lies in front of it. The service is on a tag at the top,
and NOW WATCHING or PAUSED is on a sticker at the bottom.

Lobby one-sheet, the other film and TV layout with the poster, shows the
poster in a cinema lightbox now. The lightbox has a row of yellow bulbs
and a plate that reads NOW SHOWING or PAUSED. The title and the details
are in black on a white panel beside it.

Pick of the day, the default film and TV layout, has a new drawing and a
new name: Tube. It shows a portable television. Its screen shows a frame of the episode or the backdrop
of the film, and the television becomes wider to fit that picture.
Jellyfin and Plex give the picture. If there is none, the screen shows
the middle of the poster. The title is very large beside the television,
with the series and the episode in a yellow box.

Films and TV episodes each have their own layout now. Select the two
layouts in Settings, in Film and TV layout. After the update, the two
have the layout that you had before.

Riso Print and Standard, two music layouts, are also layouts for films,
TV episodes, audiobooks and podcasts now. They are flat, for an owner
who does not want an object in perspective. A poster or a book cover
keeps its shape in them.

### For developers

#### Added

- `Client::shelf()` and `ShelfBook` in `crates/gatefold-providers`: at
  most eight other books from the library of the book, in random order.
  - Audiobookshelf: `GET /api/libraries/:id/items` with `sort=random`.
    The client keeps the library of the last session.
  - Jellyfin: `GET /Users/:id/Items` with `SortBy=Random`.
- `Live::shelf` and `NowPlaying::shelf` in `accounts.rs`. The account
  task reads the list when the book changes. The API does not show it.
- `Spoken::shelf` and `Neighbour` in `spoken.rs`.
- `Draw::tall_line()`: one line of capitals made taller. `Draw::spine_run()`:
  text down a spine at a given size.
- `vinyl()` in `nowplaying.rs`: a record with a rim, grooves, two track
  gaps, dead wax, a shine, a label and a spindle hole.
- `Draw::tall_block()`: lines of capitals made taller.
- The mockups `audiobook-off-the-shelf.png` and
  `music-record-and-sleeve.png` in `docs/planning/mockups/themes/`.
- `case()` and `tape()` in `video.rs`: the sleeve and the cassette of
  Rental tape, each as flat faces on corners traced from the mockup.
- `Face::paint_with()` in `cassette.rs`: paints a face and lets the
  caller set the ink of each panel pixel.
- The mockup `film-rental-tape.png`.
- `lightbox()` in `video.rs`: the poster case of Lobby one-sheet, as
  flat faces on corners traced from the mockup.
- The mockup `film-lobby-lightbox.png`.
- `television()` in `video.rs`: the television of Tube. It
  fills the closed lines in `crates/gatefold-render/art/tv.bin`.
  `Set` makes the straight part of the cabinet longer for a wide
  picture.
- `scripts/trace-art.py`: traces the television from the mockup
  `tv-tube-television.png` and writes `tv.bin`. It needs numpy,
  ImageMagick and potrace. The build does not run it.
- `MediaItem::wide`: a wide picture of a film or an episode. Jellyfin
  gives the frame of the episode, or a backdrop. Plex gives `thumb` of
  the episode, or `art`.
- `Accounts::wide_art_for()` and `scene::wants_wide()`: Tube
  gets the wide picture. If there is none, it gets the poster.

#### Changed

- `shelf()` in `spoken.rs` is new. `spine()` draws one spine of the row
  and `front()` draws the book that plays. The old drawing, with the
  plain spines and the number at the foot of the spine, is removed.
- `centre_label()` in `nowplaying.rs` is new. The state and the service
  are on two labels at the top. The text on the rim of the record is
  removed.
- `rental()` in `video.rs` is new. It does not use `tape_face()` and
  `sleeve()`, the flat drawings, and they are gone. The bar at the
  bottom is gone too.
- `one_sheet()` in `video.rs` is new. `rating_box()` draws an outline
  and does not show the word RATED.
- `tube()` in `video.rs` replaces `pick()`. `VideoLayout::Pick` is
  `VideoLayout::Tube`, and the value in the settings is `tube`. The old
  value `pick` still loads. The TV-guide page is gone, and
  `poster_rect()` and `label()` with it. `tall_title()` is the title
  code of `one_sheet()`, as a function for the two layouts.
- `Standard` and `RisoPrint` in `VideoLayout`, `AudiobookLayout` and
  `PodcastLayout`: the values `standard` and `riso-print`.
  `flat_layout()` and `flat_track()` in `scene.rs` make a music `Scene`
  from the item, and `nowplaying::render()` draws it.
- `Scene::media` and `Media` in `nowplaying.rs`: music, spoken or video.
  A video shows NOW WATCHING. An item that is not music, with no art,
  shows its title on a card and not a record.
- `cover_in()` in `nowplaying.rs`: Standard and Riso Print give the
  cover the shape of the art. Music with a cover that is not square
  gets this also.
- `now_playing.tv` in the settings: the layout for TV episodes.
  `now_playing.video` is for films only. Settings with no `tv` get the
  value of `video`. `NowPlayingConfig::video_for()` gives the layout
  for a kind. The button for the next layout changes the layout of the
  kind that plays.
- `tag()` in `broadcast.rs` is `pub(crate)`.
- The cards for Off the shelf, Centre Label, Rental tape, Lobby
  one-sheet and Tube in `web/src/settings.ts`.
- `docs/usage/now-playing.md` and three images, `docs/usage/services.md` and
  `docs/planning/new-themes.md`.

#### Checks

Desktop:

- `sh scripts/check.sh`: fmt, clippy with `-D warnings`, and all tests
  pass. The web UI builds. A new test checks the Audiobookshelf list.
- Renders in both orientations, compared with the mockup.
- The cases with text: six titles, and long titles and long names with a
  pause.
- The other cases: no list and no cover, a cover with the shape of a
  book, and a black and white cover.
- Centre Label: renders in both orientations, compared with the mockup.
  The cases: a long title and a long artist with a pause, no cover and no
  credits, and a black and white cover.
- Rental tape: renders in both orientations, compared with the mockup
  part by part. The cases: a film, an episode, a long title with a
  pause, no poster, and a yellow poster.
- Lobby one-sheet: renders in both orientations, compared with the
  mockup. The cases are the same as for Rental tape.
- Tube: renders in both orientations, compared with the
  mockup part by part.
  - The cases with a wide picture: a film, an episode, and a long title
    with a pause.
  - The other cases: a long title with a pause on a red poster, no
    picture, and a yellow poster.
  - A new test checks the wide picture of Jellyfin.
- Standard and Riso Print for the other kinds: renders in both
  orientations. The cases: a film, an episode, a book, a podcast, a
  long title with a pause, and no art. A new test draws each kind.

Not done:

- No check on the Pi or on the panel.
- No check with a real Audiobookshelf or Jellyfin server. The request
  for the random list has no check on a server.
- No check of the wide picture with a real Jellyfin or Plex server.
- No impeccable finish review.

## 1.4.0

Audiobooks have three new layouts that show the book as an object.
Library book shows a library hardback with its card and a due date stamp.
Paperback shows a paperback with stickers, and the title and the credits
large beside it. Open book shows the book open at its title page. A square
cover keeps its shape in all three.

Podcasts have two new layouts. On air shows a studio light box, a
microphone and the show art in a frame. The light is on while the episode
plays. Archive tape shows an open-reel tape and its box, with a typed
label for the episode.

Select the layouts in **Settings → Audiobook and podcast layout**.

### For developers

#### Added

- `crates/gatefold-render/src/book.rs`: the layouts `library`, `paperback`
  and `open-book`, each in both orientations. The drawings come from the
  approved mockups in `docs/planning/mockups/themes/`.
  - `library_book()` draws the hardback on traced corners. `card()` and
    `due_stamp()` draw the library card. `cloth_front()` draws the cloth
    binding with gilt rules for a cover that is not a book shape.
  - `paperback_book()` draws the paperback on traced corners.
  - `open_spread()` draws the open book.
- `crates/gatefold-render/src/broadcast.rs`: the podcast layouts `on-air`
  and `archive-tape`, each in both orientations.
  - `sign()` draws the light box. `microphone()` draws the microphone in
    its yoke. `framed()` draws the show art in a frame.
  - `reel()` draws the open reel. `tape_box()` draws the box with its
    label.
- `PodcastLayout` in `store.rs` and `Layout` in `spoken.rs` have `OnAir`
  and `ArchiveTape`. The button action goes through all four podcast
  layouts.
- `Face::at()` and `Face::part()` in `cassette.rs`: a point and a rect of a
  flat drawing on the panel. The layouts use them to put the cover on a
  part of a face.
- `Spoken::due` and `due_date()` in `scene.rs`: the date on the library
  card. It is one week after the local date. It is decoration.
- `AudiobookLayout` in `store.rs` and `Layout` in `spoken.rs` have
  `Library`, `Paperback` and `OpenBook`. The button action **Next
  now-playing layout** goes through all five audiobook layouts.
- `web/src/settings.ts` and `web/src/api.ts`: a card for each new layout.
- `docs/usage/now-playing.md`, `docs/design/api.md` and five images in
  `docs/images/`.
- Two podcast mockups in `docs/planning/mockups/themes/`.

#### Changed

- `docs/planning/new-themes.md` shows the eight layouts as built.

#### Checks

Desktop:

- `sh scripts/check.sh`: fmt, clippy with `-D warnings`, and all tests
  pass. The web UI builds. A new test checks the due date.
- Renders of each layout in both orientations, compared with the
  mockups. The covers: a book shape, a square, black and white, and no
  cover. The text: a long title with long names and a pause, and no
  credits. The podcast renders use the same cases, with square show art.

Not done:

- No check on the Pi or on the panel.
- No impeccable finish review. The owner reviewed each layout in detail
  and does not want one for these layouts.

## 1.3.0

Music has three new layouts with a cassette theme. Cassette and case
shows the cover as the card in a clear case, with the tape beside it.
Mixtape shows a home-made tape and the queue as a hand-made track list.
Tape deck shows the tape behind the door of a deck, and the lit key shows
play or pause. Select them in **Settings → Now-playing layout**.

### For developers

#### Added

- `crates/gatefold-render/src/cassette.rs`: the layouts `cassette`,
  `mixtape` and `tape-deck`, each in both orientations. The drawings come
  from the approved mockups in `docs/planning/mockups/themes/`.
  - `cassette()` draws the tape. `TapeLabel` sets its text, its inks and
    the ink that shows through the hubs.
  - `case_view()` draws the clear case from traced corners. `Face` puts a
    flat drawing or the cover onto four corners with a projective
    transform. `clear_over()` is the clear plastic: one white pixel in
    two.
  - `stamp()` is a postage stamp with a perforated edge. `round_stamp()`,
    `green_stamp()` and `outline_stamp()` are the rubber stamps.
  - `deck()` draws the front of the tape deck.
- `crates/gatefold-render/src/shapes.rs`: the shapes that the layouts
  share. The rounded rects and `moulding()` moved here from `video.rs`.
  `round_ring()`, `triangle()`, `line()` and `polygon()` are new.
- `Layout` in `nowplaying.rs` and in `store.rs` has `Cassette`, `Mixtape`
  and `TapeDeck`. The button action **Next now-playing layout** goes
  through all seven music layouts.
- `web/src/settings.ts` and `web/src/api.ts`: a card for each new layout.
- `docs/usage/now-playing.md`, `docs/design/api.md` and three images in
  `docs/images/`.
- `docs/planning/new-themes.md` is the plan. The three audiobook layouts
  of the plan are not in this version.

#### Changed

- The new layouts have no black band at the foot. The state and the
  service are on stamps, a tab or a key.

#### Checks

Desktop:

- `sh scripts/check.sh`: fmt, clippy with `-D warnings`, and all tests
  pass. The web UI builds.
- Renders of each layout in both orientations, compared with the
  mockups. Edge cases: a long title with a pause, no cover, and a cover
  in black and white.
- The VHS renders are the same as in 1.2.0, pixel for pixel, after the
  move of the shapes.

Not done:

- No check on the Pi or on the panel.
- No impeccable finish review. The owner reviewed each layout in detail
  and does not want one for these layouts.

## 1.2.0

The Rental tape layout for films and TV looks like a real VHS tape now.
The poster is the sleeve, with the VHS and Hi-Fi marks, a BE KIND REWIND
sticker and the notch in the open edge. The tape comes out of the sleeve,
label side up, with its reels in the windows and the episode on the label.

### For developers

#### Changed

- `crates/gatefold-render/src/video.rs`: `rental()` draws the new scene
  in both orientations. `sleeve()` draws the slipcase: the poster, the
  worn edge, the VHS and HI-FI STEREO chips, the sticker and the thumb
  notch. The notch keeps the pixels from behind the sleeve, so the tape
  shows through it. `tape_face()` draws the cassette label side up: the
  ribbed grip, the arrow, the VHS mark, the recess, the two windows with
  a full and a near-empty pack, the tape runs to the guides, the label
  with pen lines and "T-120 · SP", and two screws.
- The moulded details of the tape are dark grey: black with one white
  pixel in four (`moulding()`). The panel has no grey ink. Text never
  uses it.
- The credits line under the headline breaks only between items, never
  inside "1 H 45 MIN". It stays on one line if it fits at 28 px.
- The old edge view of the cassette and the portrait rental card are
  gone.
- `docs/usage/now-playing.md` and `docs/images/panel-film-rental.jpg`.

#### Checks

Desktop:

- `sh scripts/check.sh`: fmt, clippy with `-D warnings`, and all tests
  pass. The existing test draws every video layout with no credits, in
  both orientations.
- Renders of an episode and a film in both orientations, plus edge
  cases: no poster, a long title with no season and paused, a red
  ground and a yellow ground. The impeccable finish review asked for one
  fix (the worn edge around the notch). It is in.
- `gatefold photo show --dither nearest` with a render gives the same
  pixels in the simulator (0 differences).
- The handbook builds with `mkdocs build --strict`. The STE lint reports
  0 hard violations.

Pi Zero 2 W (Inky Impression 13.3"):

- The landscape episode render on the panel with `gatefold photo show
  --dither nearest` (refresh 26 s). The owner checked the dark grey
  moulding and the reels on the panel.

## 1.1.0

You can now update Gatefold from the web UI. Gatefold looks for a new
release once a day. When there is one, **Settings** shows what is new and
an **Install** button. Gatefold checks the signature of the release before
it installs it. If the new version does not start, Gatefold puts back the
old one.

A frame with Gatefold 1.0.0 must get 1.1.0 by hand one time. Do step 3 of
the install guide again. After that, updates come from **Settings**.

### For developers

#### Added

- `crates/gatefold/src/update.rs`: the update check, the download, the
  checks and the helper. The service finds the latest release on GitHub
  90 s after a start and then each 24 h. It downloads `gatefold-aarch64`,
  `BUILD.json`, `SHA256SUMS` and `SHA256SUMS.sig`, and checks the Ed25519
  signature with the key from `deploy/release-key.pub` (with `ring`). It
  also checks the hashes, the tag, the platform and the ELF header. Then
  it writes `update/request.json`.
- `deploy/gatefold-update.path` and `deploy/gatefold-update.service`. The
  path unit starts the root helper `gatefold update apply`. The helper
  checks the release again, keeps the old binary in
  `/usr/local/lib/gatefold/gatefold.previous` and the state files in
  `update/backup`, and restarts the service. If `/api/v1/auth` does not
  answer two times in 180 s, it puts back the binary and the settings.
  It writes the result to `update/status.json`. Before each restart, it
  runs `systemctl reset-failed gatefold.service`: the unit allows 3 starts
  in 10 minutes, and on the Pi an update and a rollback hit that limit.
- `gatefold update check` and `gatefold update fetch VERSION --dir DIR`.
- A restart keeps the picture. The service keeps the photo on the panel in
  `current-photo` and the hash of the frame in `panel-frame`. After a
  start, the slideshow shows that photo first (`Director::resume`), and
  the panel worker skips a frame with the same hash
  (`PanelWorker::spawn_after`). `gatefold panel` and `gatefold photo show`
  delete `panel-frame`.
- The API routes `GET /api/v1/update`, `POST /api/v1/update/check` and
  `POST /api/v1/update/install` (session only). `/api/v1/state` has an
  `update` object.
- The web UI: an **Updates** group in Settings before About, with the
  release notes (shown as text, cut at a "For developers" heading), the
  install states and the result of the last install. **Now** has an
  **Update** row that opens `#/settings/updates`. The page loads again
  when the version changes after a restart.
- `docs/design/updates.md`. Updates sections in `docs/usage/settings.md`,
  `install-pi.md` and `troubleshooting.md`, and the routes in `api.md`.

#### Changed

- `install-pi.sh` installs the update units when they are beside
  `gatefold.service`, makes `/usr/local/lib/gatefold` and enables
  `gatefold-update.path`. The release tarball has the two units.
- Uninstall in Troubleshooting removes the update units and
  `/usr/local/lib/gatefold`.

#### Checks

Desktop:

- `sh scripts/check.sh`: fmt, clippy with `-D warnings`, and all tests
  pass. New tests: the version order, the release key, a signed release
  passes and any change fails, a release for another platform fails, the
  GitHub answer, a healthy install, a rollback of the binary and the
  settings, a refused older or unsigned release, the owner error text,
  the update routes (a token can read, only a session installs), the
  kept frame in the panel worker, and `Director::resume`.
- `gatefold update check` and `gatefold update fetch 1.0.0` against the
  real v1.0.0 release: the signature and SHA-256 pass.
- The web UI with a 0.9.0 debug build and `GATEFOLD_DEV_UPDATES=1`:
  captures of each state at 390 px. A proxy held the download open to
  capture the downloading state. The impeccable finish review asked for
  six fixes. All six are in, and the last review result is "ship".
- Two starts of the simulator in a row: the second start reports
  `skipped=true`.
- The handbook builds with `mkdocs build --strict`. The STE lint reports
  0 hard violations on all docs.

Pi Zero 2 W (Inky Impression 13.3"):

- A 0.9.0 branch build installed with `install-pi.sh`. The script
  installs and enables `gatefold-update.path` and makes
  `/usr/local/lib/gatefold`.
- Update to the real signed v1.0.0 through the path unit and the helper:
  `status.json` is `installed`, and the SHA-256 of `/usr/local/bin/gatefold`
  agrees with the release.
- Rollback: a test drop-in stopped 1.0.0 from starting. The helper put
  back 0.9.0 and reported `rolled_back`, and the web UI answered again.
  This test found that the start limit of `gatefold.service` stopped the
  restart. The helper now runs `systemctl reset-failed` first.
- The 1.1.0 build installed by hand. Two restarts show `skipped=true`:
  the picture stays, with no refresh. The daily check runs with no
  warning.
- Not tested on the Pi: the Install button itself, because the test
  frame's web password is not known. The desktop run covers the button,
  the staging and the request file.

## 1.0.0

The first public release.

### Added

- CI and releases. Each push to a branch runs `check.yml`: the version
  check, the web UI build, `cargo fmt`, clippy, the tests and the handbook
  build. A merge to `main` runs `release.yml`. If the version in
  `Cargo.toml` has no tag, this workflow builds the ARM64 binary, signs
  `SHA256SUMS` with Ed25519 and publishes the GitHub release. `pages.yml`
  publishes the handbook to GitHub Pages.
  - `scripts/version.py` checks that a branch with code changes sets a new
    version and a changelog section. A fix sets the patch number, a feature
    the minor number, and a breaking API change the major number.
  - `scripts/package-release.sh` makes `gatefold-aarch64.tar.gz`,
    `gatefold-aarch64`, `BUILD.json` and `SHA256SUMS`. The names have no
    version, so `releases/latest/download/` always works.
  - The public release key is `deploy/release-key.pub`.
  - Desktop checks: the package script on a Pi binary. Signature and
    `sha256sum --check` with a local key pair. The handbook build with
    `mkdocs build --strict`.
- The handbook (`docs/site`, `scripts/build-docs.py`): new user guides for
  install, photos, services, now playing, settings and troubleshooting, with
  web UI captures and panel renders from synthetic data. New developer
  pages: the developer guide, the JSON API reference, and versions, CI and
  releases. These pages replace `pi-setup.md`, `serve.md`, `panel-test.md`
  and `web-ui.md`.
- A new README with release, CI and handbook links.
- Settings → About: links to the handbook and to Odd Orbit Software.

- A list of possible features (`docs/planning/possible-features.md`):
  services, photo sources, photo and now-playing features, and features for
  makers.

- Album mode and series mode, two settings that are off by default.
  - Album mode: while an album plays track after track, the panel shows the
    album and does not refresh at each track. Gatefold sees an album from
    the queue (the next track), or from the track before. A shuffled
    playlist still shows each track.
  - Series mode: for a TV show, the panel shows the show and its series
    number, not each episode.
  - The providers give the album artist (Spotify, Jellyfin, Plex,
    Navidrome), so a compilation is one album.
  - Tour Bill draws its rule only when rows follow it.
  - Pick of the day and Rental tape show "SERIES 2" in series mode.
  - Desktop checks: scene tests (a full album, the last track, shuffle, no
    queue, a compilation, the series of a show). A real Jellyfin
    server with the Jellyfin web player: track 1 showed the track. Track 2
    showed the album, and track 3 caused no refresh. The album view in the
    four music layouts. The series view in the three video layouts.
  - Pi checks: player control with Spotify, from the owner.

- Player control for the side buttons: play or pause, next track and
  previous track. During now playing, next and previous are for the
  track. Else they are for the photo.
  - Spotify: the login asks for `user-modify-playback-state`. Accounts that
    were linked before must link again. Spotify needs Premium.
  - Jellyfin: the command goes to the session that plays, if it accepts
    remote control.
  - Other services: the status line says that Gatefold cannot control
    their players.
  - The command goes through the poll task of the account. Thus a new
    Spotify token from the command is not lost. The next poll comes
    1.2 seconds after the command.
  - Desktop checks: a real Jellyfin 12.4 server in Docker, with the
    Jellyfin web player in headless Chromium. Play, pause, next and
    previous through the button API. Gatefold showed each new state.
    Tests for the Spotify refusal reasons and the Jellyfin session choice.
  - Not checked: Spotify (needs the owner's account, linked again).

- A button action that shows the web address and a QR code on the panel
  for 5 minutes. The code holds the IP address. The screen also shows the
  `.local` name. It shows also in quiet hours. While it shows, a push of
  any button closes it, and the photo draws again.
  - The pushed letter in Settings now goes off after 5 seconds. The "Last
    push" line stays for 10 minutes.
  - Desktop checks: render tests (QR size, both orientations), zbarimg
    decodes the code on the simulator panel in both orientations. Open,
    close, and close by another button, also in quiet hours, on a local
    server.
  - Pi checks: the owner pushed each button, and Settings showed its
    letter.
  - `Canvas::fill` no longer panics for a rect that starts after the right
    or bottom edge of the canvas.

- Side buttons. Settings has a Buttons group with a menu of actions for
  each button (A to D). The default is no action.
  - Photo actions: next photo, previous photo, show photos for 30 minutes.
  - Screen actions: next now-playing layout, refresh the screen, change
    the orientation.
  - Quiet-hours actions: start quiet hours now, stop quiet hours now.
  The pushed letter shows in Settings, so the owner can find each button.
  `POST /api/v1/actions/button/{a,b,c,d}` does the action of a button.
  - The Director keeps the last 50 photos for "previous", and can draw the
    current photo or scene again.
  - The button reader uses the kernel debounce (30 ms). It also ignores a
    second push of the same button within 250 ms.
  - Desktop checks: Director tests (previous, redraw), settings tests (the
    next start and end of quiet hours, the layout cycle), a debounce test.
    Each action through the API on a local server. Phone and desktop
    captures, with a finish review.
  - Pi checks: the service claims the four button lines ("reading the
    buttons" in the log).

- Last.fm and ListenBrainz accounts (bridges). Gatefold reads the track
  that the owner's player scrobbles as now playing. Then services with no
  now-playing API (TIDAL, YouTube Music, Amazon Music, Deezer) can show on
  the frame.
  - Last.fm needs the username and an API key. A release build can include
    the key (`GATEFOLD_LASTFM_API_KEY`). The art comes at 770 px, and the
    placeholder star counts as no art.
  - ListenBrainz needs only the username. The art comes from the Cover Art
    Archive, with the release that ListenBrainz matched.
  - The user agent now includes the project page, as ListenBrainz asks.
  - Desktop checks: parse tests for both services (now playing, a finished
    track, the placeholder star, the art fallbacks, error codes). Against
    the live services: ListenBrainz linked a public user and gave 404 for
    an unknown user. Last.fm refused a false key, and Gatefold showed the
    key message.
    Not tested: a successful Last.fm read, because there is no real key.

- API tokens for scripts. Settings has an API tokens group: make a token
  with a name, copy it one time, and revoke it. A script sends the token in
  an `Authorization: Bearer` header. A token can use the JSON API, but not
  the password or the token routes. Gatefold keeps only the SHA-256 hash of
  each token, in `tokens.json`. It writes the last use at most once a day.
  - Desktop checks: auth tests (make, check, restart, revoke, only the hash
    on the disk, the header format). A router test: a token reads the state
    and shows the next photo. The token and password routes refuse it.
    After a revoke, the API refuses it. Phone and desktop captures of the
    group (empty, new token, armed revoke), with a finish review and its
    fixes. Copy works on plain HTTP (the old copy command).

- HEIC upload. The photo worker runs `heif-dec` (Debian package
  `libheif-examples`) in a separate process. It writes a JPEG, and the
  usual pipeline continues from that JPEG. The install script installs the
  package. If `heif-dec` is missing, the photo fails with a message that
  names the package.
  - Desktop checks: a test of the HEIF brands. A test with libheif encodes
    a photo with `heif-enc` and decodes it with `heif-dec`. By hand: a
    JPEG with EXIF orientation 6 became HEIC with a 270° rotation, and
    `heif-dec` wrote it upright with orientation 1.
  - Pi checks: the install script installed `heif-dec` 1.23.7. A 12 MP
    HEIC decoded in 11.9 s with a peak of 100 MB in `heif-dec`.

- Quiet hours (`quiet` in the settings, off by default). From the start time
  to the end time (default 23:00 to 07:00), the slideshow stops. A switch
  also holds now playing. A photo that the owner selects still shows. The
  time zone is the system time zone, or an IANA zone from the settings.
  The Settings screen has a Quiet hours group, and the Now screen shows a
  row during quiet hours. `GET /api/v1/time-zones` lists the zones.
  - Desktop checks: Director tests for a photo hold and a full hold.
    Settings tests for times past midnight, summer time in Europe/Dublin,
    and bad times and zones. A local server started a hold at the start
    time. Phone and desktop captures of Settings and Now (Chromium only,
    not Safari), with a finish review and its fixes.

### Changed

- Design review of all now-playing layouts, with fixes:
  - Rental tape: the tape is now drawn as a VHS cassette from the owner's
    reference. It has the tape door, the VHS mark, a window band with
    curved ends, the two tape packs and a centre label. The box is in
    front of the tape. There are no stickers on the poster. The rating
    is in the line under the headline.
  - Pick of the day: the portrait pick box is beside the poster. Missing
    values show "NOT LISTED" in place of an empty slot.
  - Lobby one-sheet: the episode shows on two lines (series and episode,
    then the title).
  - Audiobooks and podcasts: a long title takes two lines on the spine.
    The narrator is larger. The ticket has no "NOW PLAYING" line and its
    show name is larger. A slab with no series shows no text.
  - Films, audiobooks and podcasts with no art show their title on a
    field of colour, not the record.
  - The condensed heading font (Archivo Extra Condensed) has a wider
    word space (+0.10 em).
  - Music: the Centre Label sleeve has a keyline in place of an offset
    shadow. No text is smaller than 28 px. The Standard portrait foot is
    on two lines.
  - Desktop checks: the workspace tests and clippy pass. Previews of every
    layout in both orientations, with normal data, long titles, a pause and
    no art. Three finish reviews (music, spoken word, film and TV).
- Music layouts, after the design review and owner previews:
  - Tour Bill: no "PRESENTS" line. A black band at the foot shows the
    service, and PAUSED when paused. The artist is in a second ink
    chosen by colour theory: yellow on red, blue, green and black, red on
    yellow and white. The list under the title shows FROM (the album),
    NEXT and THEN. The landscape cover is 900 px.
  - Riso Print: the block behind the cover is now a frame in the second
    ink, out of register. The title has no shadow copy. Its lines change
    between the two inks, but stay in one ink if the second ink is yellow.
  - Centre Label, portrait: the service, the state and the next track
    are upright on the lower arc of the record.
  - Desktop checks: the workspace tests and clippy pass. Before and after
    previews for red, blue and green covers, in both orientations.
- Lobby one-sheet: the label line "YEAR · RUNTIME · RATED" is removed.
  The values read on their own ("2023", "52 MIN"). The rating box shows
  the word RATED above the rating.
  - Desktop checks: previews of a film and a paused episode, in both
    orientations.
- Rental tape, portrait: a new layout from a design round of three. The
  owner selected "Rental counter". The box is at the top left with the
  headline beside it, and the tape comes out from behind the box. A
  rental card lists the title, the episode, the year, the rating and the
  runtime on ruled lines. A missing value shows "NOT LISTED". A stamp
  shows NOW WATCHING or PAUSED.
  - Desktop checks: the workspace tests and clippy pass. Previews for a
    film, an episode with a pause, and no art with long titles.

- Layouts for films and TV episodes, in landscape and portrait
  (`gatefold-render/src/video.rs`): Pick of the day (default), Lobby
  one-sheet and Rental tape. The owner selected three of four structures
  from an impeccable round.
  - New setting `now_playing.video`, with a group in Settings.
  - `credits` has new fields `season`, `year` and `rating`. Jellyfin gives
    them from `ParentIndexNumber`, `IndexNumber`, `ProductionYear` and
    `OfficialRating`. Plex gives them from `parentIndex`, `index`, `year`
    and `contentRating`.
  - There is no "ends at" time, because a pause makes it wrong.
  - Desktop checks: the workspace tests (two new tests), clippy and the web
    build pass. Previews of the three layouts for a film and an episode, in
    both orientations, with long titles, missing values and no art. There
    was no end-to-end check with a video on a server.

- Refresh speeds for audiobooks and podcasts (`refresh.spoken`) and for
  films and TV (`refresh.video`). The default for both is `normal` (33⅓),
  because these items play for a long time. The music speed keeps its
  setting. Desktop checks: the tests, clippy and the web build pass.

- Layouts for audiobooks and podcast episodes, in landscape and portrait
  (`gatefold-render/src/spoken.rs`).
  - Audiobooks: Listing (default) and Off the shelf. Podcasts: Admit One
    (default) and Listing. The owner selected them from two impeccable
    rounds of three structures each.
  - New settings `now_playing.audiobook` and `now_playing.podcast`, with a
    group in Settings.
  - `MediaItem` has a new `credits` field: narrator, series, part, episode
    number, release date and publisher. Audiobookshelf gives the narrator
    and the series. It gives the episode number and the date from
    `/api/items/:id`, with one request for each new episode. Spotify gives
    the publisher and the date of an episode.
  - Jellyfin `AudioBook` items are now of the kind `audiobook`, not
    `podcast_episode`.
  - Anticipation stays for music only.
  - Desktop checks: the workspace tests (three new tests), clippy and the
    web build pass. Previews of the four layout sets in both orientations,
    with long titles, a pause, missing credits and no art. On the local
    server with Audiobookshelf 2.39.0, a book with a narrator and a series
    shows the Listing. A change to Off the shelf in the settings refreshes
    the frame.

- Audiobookshelf service (audiobooks and podcasts).
  - Login with the server address, username and password. Admin rights are
    not necessary. Gatefold keeps the refresh token, encrypted, and saves
    the new token after each refresh. Older servers give a token that does
    not end. Gatefold keeps that token.
  - Gatefold reads `/api/me/listening-sessions` and `/api/session/:id`. A
    sync older than 45 s is a pause. An open session with no sync for
    2 hours is a stopped player.
  - The new media kind `audiobook`.
  - Desktop checks with Audiobookshelf 2.39.0 in Docker and a user without
    admin rights. They were a wrong password, a link, play, a pause after
    50 s, a restart with the saved token and a close. Two unit tests.

- Rust workspace (edition 2024, Rust 1.96) with two crates:
  - `gatefold-panel`: panel profiles, EEPROM detection, the EL133UF1 driver
    for the Inky Impression 13.3" and a PNG simulator.
  - `gatefold`: the command-line program. It has two commands for milestone 1:
    - `gatefold panel info` reads the HAT EEPROM and shows the selected
      profile.
    - `gatefold panel test` shows a test pattern at a selected refresh speed
      and prints the times. With `--simulator FILE.png`, it writes a PNG and
      does not use the panel.
- A test that compares the EL133UF1 driver with the Pimoroni `inky` 2.8.0
  driver. The fixture is a record of the Pimoroni driver on the owner's Pi,
  with fake GPIO and SPI. The test covers the three refresh speeds and checks
  each pin change and each byte, including the two image halves.
- `tools/reference/capture_inky_transcript.py`, which makes that fixture.
- `scripts/check.sh` (format, clippy, tests), `scripts/build-pi.sh` and
  `scripts/aarch64-zig-cc` (cross-compile for the Pi with Zig).
- `THIRD-PARTY-NOTICES.md` with the Pimoroni MIT notice.
- `PanelWorker`: the thread that owns the panel. It has one slot for the next
  frame, a start time for each request, a same-content check and a report
  for each request. It uses only `std` threads.
- `docs/design/panel.md` and `docs/usage/panel-test.md`.
- `gatefold-render`: the photo pipeline. It decodes JPEG, PNG and WebP, and
  applies the EXIF orientation. It fits the photo to the screen (cover with a
  focus point, or contain), in landscape or portrait. Then it dithers the
  photo to the panel palette. Read `docs/design/render.md`.
- The `Pimoroni` dither method: a port of the Pillow Floyd–Steinberg that
  Pimoroni's `inky` uses. It gives the same pixels as Pillow. It is the
  default. The Gatefold linear-light method stays available.
- `gatefold photo show FILE`: shows one photo on the panel, or writes it to a
  PNG with `--simulator`.
- `PRODUCT.md` and the design direction for the panel layouts and the web UI.
- `gatefold serve`: the slideshow and the web API (`/api/v1/`). Photo upload,
  processing in one worker thread, settings, state, previews and the next-photo
  action. There is no password yet, so it listens on `127.0.0.1` by default.
  Read `docs/usage/serve.md`.
- `gatefold-core`: the Director, a pure state machine. This version has only
  the slideshow (upload order or shuffle, interval, retry after a failed
  refresh).
- The `.gfb` frame file: one frame with its panel profile and palette hash.
- `deploy/gatefold.service` and `scripts/install-pi.sh`.
- Dither `auto` (the default): each photo gets the Pimoroni method with a
  shadow lift, or the Gatefold method if the photo is muted. The owner can
  set the method for each photo. This comes from a comparison on the panel
  with the owner's photos.
- The owner password and login sessions for the web UI. The first password
  needs a setup code from the log.
- `/api/v1/events` (server-sent events), catalogue numbers for photos, a
  whole-photo preview for the focus point, and `POST /api/v1/photos/{id}/show`.
- `serve` listens on `0.0.0.0:8080` by default.
- The web UI (`web/`), phone first, embedded in the binary:
  - Now: the frame preview, the state in words, the next photo, and a
    refresh band with a record that turns at the chosen speed.
  - Photos: upload from the camera roll, and catalogue numbers (GF-0001).
  - A page for each photo: a crop editor for the focus point, the two
    frames, the slideshow switch, the colour method and remove.
  - Settings: orientation, slideshow, refresh speed as 33⅓ / 45 / 78, the
    now-playing layout, the photo colour and the password.
  - Services: the crate, ready for the next release.
  - Read `docs/usage/web-ui.md`.
- Accounts (`gatefold-providers`): link Spotify, Navidrome (and other
  Subsonic servers), Jellyfin and Plex from the Services screen.
  - Each enabled account has a polling task: every 5 s during playback and
    for 20 minutes after, every 10 s when idle.
  - The crate sets the priority. Drag a record, or use the arrow keys.
  - Secrets are in `secrets.bin`, encrypted with XChaCha20-Poly1305.
  - The Now screen shows the account that has the frame, with the art.
  - Music now shows on the panel, in four layouts: Tour Bill, Centre Label,
    Riso Print and Standard. Each has a landscape and a portrait version.
    `gatefold-render` draws the text after dithering, as solid pixels, with
    three static cuts of Archivo. rustybuzz shapes the text.
  - Text in other scripts. The program includes Noto Sans for Greek,
    Cyrillic, Thai, Arabic, Hebrew and Devanagari. For Japanese, Korean and
    Chinese, Gatefold reads Noto Sans CJK from the system. Right-to-left text uses the Unicode
    bidirectional algorithm. Chinese and Japanese lines break between
    characters. `install-pi.sh` installs `fonts-noto-cjk`. The rasterizer is
    now ab_glyph, which reads each glyph only when it is necessary.
  - NOW, NEXT and THEN. Spotify and Jellyfin give up to two items of the
    queue. Navidrome gives them only when the player saves its play queue.
    Plex gives none. Tour Bill shows
    the three rows. The other layouts show NEXT.
  - Anticipation (setting `now_playing.anticipate`, on by default). The
    refresh of the next track starts before the current track ends: the
    refresh time of the panel plus 4 s for the drawing. A wrong prediction
    causes one more refresh. Gatefold does not anticipate after a short
    track.
  - The Director has a now-playing scene. It waits 3 s after a change, and
    shows the interrupted photo again when playback stops.
  - `cargo run -p gatefold-render --example nowplaying -- OUT [COVER]`
    writes a preview of each layout.
  - When the frame cannot find the name of a server, the login step says
    so and tells you what to change. Each login step that fails goes to
    the service log.
- Warm and cold refresh times in the panel profile, and
  `PanelProfile::expected_refresh`. A refresh within 20 s after the previous
  refresh uses the warm time. `gatefold panel info` shows the two times. The
  simulator uses them when `realistic_timing` is on.

### Checks

- Desktop: `sh scripts/check.sh` passes. The six panel worker tests passed
  20 times in sequence.
- Pi (2026-12-19, Pi Zero 2 W, Inky Impression 13.3", `display_variant` 21):
  - `gatefold panel info` reads the EEPROM correctly.
  - `gatefold panel test --pattern bands --speed fast` shows the six colour
    bands. Times: setup 0.33 s, transfer 0.78 s.
  - Refresh times. Cold means idle for 40 s or more. Warm means idle for 20 s
    or less.
    - FAST: 14.31 s cold, 7.61 s warm.
    - MEDIUM: 22.82 s cold, 12.51 s warm.
    - NORMAL: 26.13 s cold, 18.72 s warm.
  - The release binary for the Pi is 910 KB.
- Pi, `gatefold serve` as a systemd service (2026-12-19):
  - The service detects the panel and shows uploaded photos. systemd rates
    the unit hardening 3.2 ("OK").
  - A 12 MP JPEG takes 11.2 s to process for both orientations. The peak
    memory is 156 MB. After processing, the service uses 39 MB.
  - Refresh at NORMAL: 27.6 s cold, 19.6 s warm. One earlier refresh took
    36 s. It came directly after a 12 MP photo, while a second photo was in
    processing. We do not know the cause yet.
  - On stop, the service waits for the refresh in progress (25 s in a test).

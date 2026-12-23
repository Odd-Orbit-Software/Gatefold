---
version: 1
slug: "crates-gatefold-render-src-layouts"
primary_target: "crates/gatefold-render/src/layouts"
related_targets: []
---

# Panel now-playing scenes

Scope: the now-playing scenes that `gatefold-render` draws for the 1600 × 1200
Spectra 6 panel, landscape and portrait. Mode: Experience (the work leads; the
viewer looks from across the room for a few seconds and never touches it).

Four layouts, chosen by the owner in Settings: Tour Bill (default), Centre
Label, Riso Print, Standard. Decision 2026-12-19: the owner liked all four
directions of the round and kept them all. No account or user names ever
appear on the panel; a source, when shown, is the service name only.

Constraints: text is drawn after dithering as solid black or white, at 28 px
or more; colour only in solid fields and accents; no grey in the layout
itself; slots stay fixed from track to track; states are words.

Unresolved: the measured panel palette (placeholder now); the Standard blur
treatment on six inks; portrait versions of each layout.

## Small panels (2026-12-22)

Scope added: the panels of 600 × 400 to 800 × 480 (4" to 7.3"), landscape
and portrait. Decision of the owner: start with the most basic layout,
Standard, and nothing else. The same contract applies, with these changes:

- One layout, Standard, for each kind of item (music, film, TV, audiobook,
  podcast). The layout settings have no effect.
- Four items only: the cover, the title, the artist and the state line
  (the service name, or PAUSED and the service name). No NEXT line.
- The limit for text is a real size, not 28 px. The state line is 3.1 mm
  or more. The title is 4.6 mm or more, and 3.9 mm or more when a long
  title becomes smaller. Each size is a part of the short side of the panel.
- 4:3 landscape and all portrait: the cover above the text, on the centre
  line. The title hangs under the cover. A long title gets two lines of
  almost the same width.
- 3:2 and wider in landscape: the cover at the left. The text block is at
  the bottom of the column beside it, left-aligned. Its last line is on
  the bottom edge of the cover.
- The ground has the colours of the cover and no shape of the cover. It
  becomes black where the text starts, so the text is on black. On 7 colours it uses the Pimoroni dither after a change to
  linear light. The Gatefold dither puts green dots in a dark neutral
  area on that palette.
- Text is solid white on the dark ground. No grey, no account name.
- The state line is quiet: the service in the text weight, PAUSED in
  bold. A long service name gets less letter space, then PAUSED goes on
  its own line, and "…" is the last step.

The address screen follows the same size rules and stays black on white.
The quiet zone of the code is a part of the margin, and the code takes
the room that the text does not use.

Finish review (2026-12-22): disposition "fix" with eight material fixes.
All eight are in the build. The second review found the eight fixes complete
and gave one more: text on coloured dots on the 4" and 7.3" panels. That
fix and its two minor notes are in the build, with a test. Review renders: `.impeccable/review/panel/small`
and `.impeccable/review/small-panel-web`.

### Cassette and case: the text column has a limit (2026-12-22)

The owner saw text behind the tape on the 13.3" panel ("text overrunning
on the next up text, its behind the cassette"). The column of the title,
the artist and NEXT is above the tape (812 × 402 in landscape). It had no
limit for its height. The photo of the owner (2026-12-23) shows the
fault: "Frost Is All Over" by "The Mary Wallopers, Radie Peat", next
"Crowns Of England". The title has two lines at the full size, and the
artist has two lines. The block went 46 px below the column, and the tape
hid the lower part of NEXT. The render with the code of 1.5.0 shows the same picture.

Rule: the block is never higher than its column. The title has 62 % of
the height, and less when the artist and NEXT need more than the
remainder. The title is the hero, thus the artist gives way first. An
artist of two lines goes on one line, not more than 15 % smaller, if the
title is then larger. If the title then loses letters, the artist gets
one line at a smaller size (34 px at minimum), and then NEXT goes away. A
step applies only if it shows the full title. If no step does, the block
of the first step stays. A track that fitted before shows the same
pixels. For the track of the owner, the title keeps 152 px and the artist
has one line of 60 px. Evidence:
`.impeccable/review/panel/cassette-column/` (`frost-l-before-after.png`
is the track of the owner). First finish review: one fix for the steps,
applied. Second finish review (2026-12-23): ship, no necessary fix.

Open, from the second review: the one-line rule applies to an artist of
about 29 to 32 letters. A longer artist keeps two lines at 66 px, and the
title goes from 152 px to 118 px. A lower limit than 85 %, or a smaller
artist of two lines, can make that step smaller. A title that ends with
"…" gets the rules of a title that lost letters.

### More music layouts for small panels (2026-12-22)

Decision of the owner: "lets work on some of the other layouts, they do
not need to remain the same, they can be similar in spirit". Scope: Tour
Bill, Centre Label and Riso Print for music, on the five small panels,
landscape and portrait. Films, TV, audiobooks and podcasts stay in
Standard. A small panel shows Standard for Cassette, Mixtape and Tape
deck.

Each layout keeps the one idea of its 13.3" layout and is a new
arrangement for the size:

- Tour Bill: a gig poster. One solid ink from the cover (black with no
  cover, and then the slot of the cover is white). The title is the
  hero: the largest capitals that fit across the full width, one or two
  lines (three in portrait, four on a tall portrait panel). The cover is
  below it at the left, with the artist in the second ink beside it. FROM
  and NEXT are rows at the bottom of that column, with the last baseline
  on the bottom edge of the cover. A band at the foot has the service,
  and PAUSED at the right. Portrait: title, cover in the centre of its
  room, artist at a fixed baseline, band. A tall portrait panel (height
  1.5 × the width or more) also has a NEXT row below the artist. No FROM
  in portrait.
- The rows of Tour Bill have one form for each panel (`RowForm`), from
  the smallest room that the panel can give: Large (value below its
  label, in the artist size), Stacked (value below its label, in the
  smallest size) or Inline (value at the right of its label). The text
  of a track does not change the form. An inline value gets a second
  line before it gets "…".
- Centre Label: a record half out of its sleeve on one ink of the cover
  (yellow with no cover). The record has grooves, a light and a label of
  one ink with no text. Two labels at the right: the service (green),
  then the state. NOW PLAYING is an outline label on the ground ink.
  PAUSED is a solid red label (white on a red ground). NEXT is a block at
  the bottom of that column, on the bottom edge of the sleeve, in the
  artist size if it fits. The title is at the right below the record,
  with a rule and the artist in capitals under it. Portrait: the two
  labels in a row above the sleeve. If the two do not fit, NOW PLAYING
  goes away and PAUSED stays. On a tall portrait panel, NEXT is below the
  record. If no NEXT shows, the sleeve and the record are in the centre
  of the room between the labels and the title.
- Riso Print: white paper. The cover at the left with a frame in the
  second ink, out of register. The service and the state at the top of
  the column, the title with one ink to a line, the artist, the album, and
  NEXT on the bottom edge of the cover. A long title keeps its letters:
  first the album goes away, then the artist becomes smaller and the
  title gets a fifth line, then the title becomes smaller, then NEXT
  goes away. Portrait: cover above the title and the artist. A portrait
  panel on which the cover keeps the full width also has the album and
  NEXT at the foot.
- The second ink of Riso Print is yellow only if the cover has yellow.
  If not, it is red for a blue cover and blue for the others. With a
  yellow second ink, the second title line is black.

Rules that apply to the three:

- The sizes are those of Standard (`Sizes`). The title is 4.6 mm or more
  and the smallest text is 3.1 mm or more.
- Text is solid ink. No grey, no account name, states as words.
- The margin stays empty, but the band of Tour Bill goes to the edges.
- "…" is the last step for a text that is too long.
- A hole is a fault: a cover or a record is in the centre of its room
  when no other item fills the room.
- The web Settings page shows the four layouts for a small panel, with a
  drawing and a description for the small arrangement of Tour Bill,
  Centre Label, Riso Print and Standard. The button action "Next
  now-playing layout" goes through the four.

Finish reviews (desktop renders only, `.impeccable/review/panel/small-music/`):

- Round 1 (`round1/`): fix. Five material fixes: the Riso title was cut
  on 600 × 400, holes on tall portrait panels, Riso lost its signatures
  with a yellow second ink, the Tour Bill rows changed form with the
  text, NEXT was at the smallest size in an empty column. All applied.
- Round 2 (`round2/`): fix. Two material fixes: the hole of Centre Label
  in portrait with no next track, and the album cut on the 600 × 400
  Tour Bill. The two are applied.
- Round 3 (the current files): ship. The two fixes are complete and the
  batch has no material regression. Not in the evidence: an album that
  is too long for two lines. In the inline rows, the second line is for
  all the rows or for none.
- To judge on a real panel: the green service label on a red ground, and
  the yellow Riso frame next to a yellow cover.

Unresolved:

- The other layouts (Cassette, Mixtape, Tape deck, and the layouts for
  spoken word and video) for small panels.
- Orange as a layout ink.
- The 4" and 7.3" sizes on a real panel. The owner has only the 5.7".

## Direction contract

THESIS: The frame is a printed object for each track, not a now-playing screen; it refuses the category default of a centred cover floating on a glowing blur (kept only as the Standard option, done honestly).
OWN-WORLD: Six inks only: black, white, and one solid ink field per scene taken from the cover (yellow, red, blue or green). Tour Bill: opaque screen-ink ground, huge condensed capitals, a tour-date list. Centre Label: sleeve, black disc, one-ink centre label, rim text. Riso: white stock, spot-ink frame out of register, two-ink title.
STORY: From across the room the viewer knows the track and artist in two seconds, and what comes next in five. The owner never sees an account name.
FIRST VIEWPORT: Tour Bill landscape: cover 840 × 840 at top left on the ink field; title in two lines of condensed capitals at the right, about 200 px; artist under it in a second ink; NOW / NEXT / THEN list below; a black band of 200 px across the bottom with the service name only.
FORM: four layouts, all from one round; Centre Label was position 4 (the roll), Tour Bill my pick, Riso a competitive challenger, Standard the canon. seed:9cc3d7547978754a
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

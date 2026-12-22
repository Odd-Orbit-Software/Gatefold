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

Unresolved:

- Other layouts for small panels.
- Orange as a layout ink.
- The 4" and 7.3" sizes on a real panel. The owner has only the 5.7".

## Direction contract

THESIS: The frame is a printed object for each track, not a now-playing screen; it refuses the category default of a centred cover floating on a glowing blur (kept only as the Standard option, done honestly).
OWN-WORLD: Six inks only: black, white, and one solid ink field per scene taken from the cover (yellow, red, blue or green). Tour Bill: opaque screen-ink ground, huge condensed capitals, a tour-date list. Centre Label: sleeve, black disc, one-ink centre label, rim text. Riso: white stock, spot-ink frame out of register, two-ink title.
STORY: From across the room the viewer knows the track and artist in two seconds, and what comes next in five. The owner never sees an account name.
FIRST VIEWPORT: Tour Bill landscape: cover 840 × 840 at top left on the ink field; title in two lines of condensed capitals at the right, about 200 px; artist under it in a second ink; NOW / NEXT / THEN list below; a black band of 200 px across the bottom with the service name only.
FORM: four layouts, all from one round; Centre Label was position 4 (the roll), Tour Bill my pick, Riso a competitive challenger, Standard the canon. seed:9cc3d7547978754a
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

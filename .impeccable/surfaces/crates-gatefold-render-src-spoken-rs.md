---
version: 1
slug: "crates-gatefold-render-src-spoken-rs"
primary_target: "crates/gatefold-render/src/spoken.rs"
related_targets: []
---

# Spoken-word scenes

Scope: the audiobook and podcast scenes that `gatefold-render` draws for the
1600 × 1200 Spectra 6 panel, landscape and portrait. Mode: Experience. The
world is the panel world of the music layouts (six inks, solid fields,
Archivo condensed capitals, text solid after dithering at 28 px or more).

Decision 2026-12-19: the owner kept two of the three dealt structures in
each round. Audiobooks: Listing (default) and Off the shelf. Podcasts:
Admit One (default) and Listing. The Listing is one layout for both kinds.
The owner wants series and number, and the author and narrator credits.

Unresolved: film and TV scenes (next round); chapter progress (not asked
for); the measured panel palette.

## Direction contract

THESIS: Spoken word is printed as programme ephemera, not as a music layout with a book in it: a reading is a radio-guide listing with its reader credited, a book comes off its shelf with its series number, and an episode is a numbered ticket because the show art never changes. It refuses a cover over a progress bar.
OWN-WORLD: Listing: white stock, cover left, one cover-ink slab (SERIES · PART n, SHOW · EPISODE n), the title in Display capitals, an 8 px rule, READ BY and WRITTEN BY credits, a 180 px black foot band with AUDIOBOOK or PODCAST and the service. Shelf: cover-ink ground, plain black spines, a white spine with the title read downwards and a yellow number tag, a black shelf board. Ticket: cover-ink ground, white ticket with a 6 px border, a dashed perforation, a stub with EPISODE and the number (or the month and day) very large.
STORY: From across the room, the viewer knows the book and its reader, or the show and the episode, in two seconds; the series part or episode number in five.
FIRST VIEWPORT: Listing landscape: cover 900 at 60,60; column x 1010 to 1540 with slab 96 px, title up to 160 px in four lines, credits from y 600, band from y 1020. Ticket landscape: ticket 1460 × 980 at 70,110, stub to x 468 with the number up to 440 px, art 460 at 528,160, show name 110 px, title up to 180 px above a rule at y 910.
FORM: audiobook round dealt Listing at position 2 and Shelf at position 3 (seed:17449f9fee796b82); podcast round dealt Ticket at position 2 and Listing at position 3 (seed:d46319f490684f3a). The owner took both on each.
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

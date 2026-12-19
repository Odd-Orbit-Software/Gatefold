---
version: 1
slug: "crates-gatefold-render-src-video-rs"
primary_target: "crates/gatefold-render/src/video.rs"
related_targets: []
---

# Film and TV scenes

Scope: the film and TV episode scenes that `gatefold-render` draws for the
1600 × 1200 Spectra 6 panel, landscape and portrait. Mode: Experience, in
the panel world of the music layouts.

Decision 2026-12-19: the owner kept three of four structures: Pick of the
day (default), Lobby one-sheet and Rental tape. The owner asked that the
rental tape look like a real video tape, and that the one-sheet take its
ground ink from the poster. The owner removed the "ends at" time: a pause
makes it wrong and a correction costs a refresh.

Unresolved: the measured panel palette.

## Direction contract

THESIS: A film or an episode is printed as the paper of going to the pictures or the video shop: a guide's boxed pick, a lobby one-sheet, a rental tape out of its sleeve. The full poster always leads. It refuses a backdrop still with a progress bar.
OWN-WORLD: Pick: white page, poster right at full height, black column rules, the headline in Display capitals, a pick box in one poster ink, a ruled row of YEAR, RUNTIME, RATED. One-sheet: a poster-ink ground, the poster in a black frame, NOW SHOWING over an 8 px rule, a billing row with a solid rating box. Rental: a poster-ink ground, a black case around the poster, a black cassette with a white label, a reel window and grip ridges, round stickers for the rating and the episode, a black floor.
STORY: From across the room, the viewer knows the film or the show in two seconds, and the episode, year and rating in five.
FIRST VIEWPORT: Pick landscape: poster 746 × 1120 at the right; headline from y 160; pick box 580 to 880; ruled row from 940. One-sheet landscape: frame 760 × 1120 at 50,40; title up to 250 px from y 200; billing row at baseline 900. Rental landscape: sleeve 646 × 950 at 60,110; cassette 980 × 540 at 520,330 behind it; floor from y 1090.
FORM: one round of four: Pick of the day was the dealt lead, the one-sheet my own top candidate added at the owner's request for four, the rental the third dealt structure (seed:d5367c52b2cf6265). The owner took three.
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

---
version: 1
slug: "web-src-index-html"
primary_target: "web/src/index.html"
related_targets: []
---

# Web UI

Scope: the owner's web UI (Now, Photos, Services, Settings), served by the
Pi on the LAN. Mode: Operate. Phone first; the desktop gets a wider version of
the same screens. Code-led.

Audience and job: the owner sets Gatefold up once, then makes small changes:
uploads photos from the camera roll, reorders accounts, picks a layout and
refresh speed, checks what is on the frame.

Constraints: small bundle (Pi Zero 2 W); plain TypeScript and esbuild; drag
reorder with up and down buttons for keyboard users; the UI must not clash
with a panel preview in any layout, at the shape of any supported panel
(4:3 for the 13.3" and 5.7" panels, 3:2 to 5:3 for the 4" and 7.3" panels).

## Direction contract

THESIS: A quiet record-shop back room around a colourful frame: the UI is black and white so the panel previews and photos carry all colour; it refuses both the Paperphase warm paper and a dark streaming-app shell.
OWN-WORLD: White ground, black type and rules, the six panel inks only as small solid status marks (playing, paused, needs login, error). Records-in-a-crate grammar: accounts are record spines in a stack, photos carry catalogue numbers, the refresh speed control is a 33⅓ / 45 / 78 switch.
STORY: The owner sees what is on the frame now, reorders accounts by moving records in the crate, uploads photos in one tap, and sets layout and speed without reading docs.
FIRST VIEWPORT: Phone, Now screen: the panel preview at full width in its real aspect, the live state as words under it, the account that owns the screen, and the next refresh; a bottom tab bar for Now, Photos, Services, Settings.
FORM: a quiet black-and-white Operate shell with the record-crate grammar, separate from the panel layouts. seed: none (pinned) "should it be seperate to the panel layouts?" then "yeah sounds good" (owner, 2026-12-19, approving a separate quiet black-and-white UI with the record-crate structure), and for the first surface the owner's answer to the device question: phone first, the desktop gets a wider version of the same screens (owner's choice, 2026-12-19).
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

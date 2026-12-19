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
with a panel preview in any of the four layouts.

## Direction contract

THESIS: A quiet record-shop back room around a colourful frame: the UI is black and white so the panel previews and photos carry all colour; it refuses both the Paperphase warm paper and a dark streaming-app shell.
OWN-WORLD: White ground, black type and rules, the six panel inks only as small solid status marks (playing, paused, needs login, error). Records-in-a-crate grammar: accounts are record spines in a stack, photos carry catalogue numbers, the refresh speed control is a 33⅓ / 45 / 78 switch.
STORY: The owner sees what is on the frame now, reorders accounts by moving records in the crate, uploads photos in one tap, and sets layout and speed without reading docs.
FIRST VIEWPORT: Phone, Now screen: the panel preview at full width in its real aspect, the live state as words under it, the account that owns the screen, and the next refresh; a bottom tab bar for Now, Photos, Services, Settings.
FORM: the Centre Label grammar adapted to an Operate surface, separate from the panel layouts by the owner's decision. seed:9cc3d7547978754a
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

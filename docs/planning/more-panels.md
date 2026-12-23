# Plan: support for the smaller Inky Impression panels

Status: the code of step 1 is on the branch `small-panels`. The owner
agreed to this plan on 2026-12-22.

Gatefold 1.5.0 supports one panel, the Inky Impression 13.3". This plan adds
the five smaller panels of the same family.

## The panels

| Panel | Size (px) | Inks | Controller | EEPROM variant | Speeds | Owner has it |
|---|---|---|---|---|---|---|
| 13.3" | 1600 × 1200 | Spectra 6 | EL133UF1 | 21, 27 | 3 | Yes |
| 5.7" | 600 × 448 | 7 colours | UC8159 | 14 | 1 | Yes |
| 4" (first model) | 640 × 400 | 7 colours | UC8159 | 15, 16 | 1 | No |
| 7.3" (first model) | 800 × 480 | 7 colours | AC073TC1A | 20 | 1 | No |
| 4.0" (2025 model) | 600 × 400 | Spectra 6 | E640 | 25 | 3 | No |
| 7.3" (2025 model) | 800 × 480 | Spectra 6 | E673 | 22, 26 | 3 | No |

Notes:

- The 4" and the 7.3" each have two models. The owner decided to support
  the two models of each.
- The 7-colour panels have the six Spectra 6 inks and orange. Their
  controllers use different codes for the inks.
- Each small panel has one controller. Its chip select is BCM 8. The 13.3"
  has two controllers, with chip selects on BCM 26 and BCM 16.
- In landscape, the buttons of the 5.7" are on the left. Portrait uses the
  rule of the 13.3": the top of the picture is the right edge of the
  panel. Thus the buttons are at the bottom. The owner has no preference
  (2026-12-22).
- On the small panels, BCM 16 is button C. The buttons are A = 5, B = 6,
  C = 16 and D = 24. The owner pushed each button of the 5.7" on
  2026-12-22 to measure this.
- The pixel density of the panels is almost the same: 128 to 189 pixels
  for each inch, against 150 for the 13.3". Thus text of 28 px has almost
  the same real size on each panel.

## Checks without the hardware

The owner has the 13.3" and the 5.7" only. For the other four panels, the
checks are these:

- The transcript test compares the bytes of each driver with the bytes of
  the Pimoroni driver (`docs/design/panel.md`).
- The simulator draws each layout at the size of each panel.

The documentation must say that Gatefold is not tested on these four
panels.

## Steps

1. **Colour model, panel selection and the UC8159 driver.** Complete on
   the branch.
   - `Colour` has orange. Each profile gives the native code of each ink.
   - The EEPROM selects the profile, and the profile selects the driver
     and the wiring.
   - `--panel MODEL` selects a profile for the simulator.
   - Checks on the 5.7": `panel info`, `panel test` and `photo show`.
2. **The service on the 5.7".** Complete on the branch. Photos, the
   address screen and the buttons. The web UI uses the size of the panel
   for its previews. It hides the speed setting on a panel with one
   speed.
3. **Layouts for small panels.** Standard is complete on the branch, for
   each kind (music, film, TV, audiobook and podcast), landscape and
   portrait. Tour Bill, Centre Label and Riso Print are complete on the
   branch for music. Tube (films and TV), Listing (audiobooks and
   podcasts) and Admit One (podcasts) are complete on the branch.
   Settings shows only the layouts that a small panel has.
   `docs/design/render.md` gives the sizes and the arrangements. The
   layouts that remain are:
   - Music: Cassette, Mixtape and Tape deck.
   - Films and TV: Lobby one-sheet and Rental tape.
   - Audiobooks: Off the shelf, Library book, Paperback and Open book.
   - Podcasts: On air and Archive tape.
   - Riso Print for films, TV, audiobooks and podcasts.

   Add them later, one design round for each.
4. **The other three controllers.** Complete on the branch, but not
   tested on a panel. AC073TC1A, E640 and E673, each with a transcript
   test. `docs/design/panel.md` gives the sequences and the busy waits.
5. **Documentation.** Complete on the branch. The installation guide and
   the README name each panel and say which ones are tested.

Each change to a panel layout or to the web UI goes through an impeccable
review before it is complete.

## Rules for the small layouts

- A layout for a small panel is a new design. It is not a 13.3" layout at
  a smaller scale: at 0.375 times, text of 28 px becomes 10 px.
- The aspect ratios go from 4:3 (5.7") to 5:3 (7.3"). A small layout uses
  positions that are relative to the panel size.
- The limit for the smallest text is a real size, not a number of pixels.
- A small layout shows fewer items. Standard shows the cover, the title,
  the artist and the state.
- A small layout keeps the one idea of its 13.3" layout. It can have a
  different arrangement.

## Open items

- **Warm and cold times on the 5.7".** Five refreshes gave 38.85 s four
  times and 33.91 s one time. The short one started immediately after a
  refresh. The profile uses 38.9 s for the two conditions.
- **Dither on 7 colours.** On a synthetic chart in the simulator, the
  two methods put coloured dots in a grey ramp. On the panel, the owner
  said that the chart with the Pimoroni method "looks good" (2026-12-22).
  The owner must compare the two methods on the panel with real photos.
- **Palette of the 7-colour panels.** The profile uses the palette of
  Pimoroni's driver. It is not measured.
- **Orange as a layout ink.** The layouts use four inks for solid fields.
  On a 7-colour panel, orange can be a fifth.

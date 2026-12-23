---
name: Gatefold
description: The owner web UI of a colour e-paper frame. Black and white, so that the photos and panel previews carry all the colour.
colors:
  paper: "#ffffff"
  paper-2: "#f2f2f2"
  ink: "#141414"
  mute: "#595959"
  hair: "#d8d8d8"
  ink-red: "#c3312d"
  ink-yellow: "#e6c02a"
  ink-green: "#2c7a41"
  ink-blue: "#2747b3"
typography:
  display:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "clamp(2.75rem, 2.2rem + 2vw, 3.5rem)"
    fontWeight: 800
    lineHeight: 0.9
    letterSpacing: "0.01em"
    fontFeature: "\"tnum\" 1"
    fontVariation: "\"wdth\" 68"
  headline:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "2.125rem"
    fontWeight: 800
    lineHeight: 1.05
    letterSpacing: "-0.01em"
    fontVariation: "\"wdth\" 75"
  title:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1.4375rem"
    fontWeight: 800
    lineHeight: 1.05
    letterSpacing: "-0.01em"
    fontVariation: "\"wdth\" 75"
  title-sm:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1.1875rem"
    fontWeight: 800
    lineHeight: 1.05
    letterSpacing: "-0.01em"
    fontVariation: "\"wdth\" 75"
  catalogue:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1.4375rem"
    fontWeight: 800
    lineHeight: 1
    letterSpacing: "0.01em"
    fontFeature: "\"tnum\" 1"
    fontVariation: "\"wdth\" 68"
  spine:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1.1875rem"
    fontWeight: 800
    letterSpacing: "0.04em"
    fontVariation: "\"wdth\" 72"
  rpm:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1.75rem"
    fontWeight: 800
    lineHeight: 1
    fontVariation: "\"wdth\" 70"
  body:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.45
    fontFeature: "\"tnum\" 1"
    fontVariation: "\"wdth\" 100"
  body-sm:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.45
  label:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 600
    letterSpacing: "0.06em"
    fontVariation: "\"wdth\" 85"
  caption:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 650
    letterSpacing: "0.06em"
  wordmark:
    fontFamily: "Archivo, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 800
    letterSpacing: "0.14em"
    fontVariation: "\"wdth\" 112"
rounded:
  hairline: "1px"
  sm: "2px"
  pill: "14px"
spacing:
  s1: "4px"
  s2: "8px"
  s3: "12px"
  s4: "16px"
  s5: "24px"
  s6: "32px"
  s7: "48px"
components:
  button-primary:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "0 16px"
    height: "44px"
  button-primary-hover:
    backgroundColor: "#2e2e2e"
  button-secondary:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 16px"
    height: "44px"
  button-secondary-hover:
    backgroundColor: "{colors.paper-2}"
  button-danger:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink-red}"
    rounded: "{rounded.sm}"
    padding: "0 16px"
    height: "44px"
  button-danger-hover:
    backgroundColor: "#fbefee"
  button-danger-confirm:
    backgroundColor: "{colors.ink-red}"
    textColor: "{colors.paper}"
  button-disabled:
    backgroundColor: "{colors.paper-2}"
    textColor: "{colors.mute}"
  input:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "44px"
  segmented-option:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    height: "44px"
  segmented-option-selected:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  tab-bar:
    backgroundColor: "{colors.paper}"
    height: "64px"
  tab:
    textColor: "{colors.mute}"
    typography: "{typography.caption}"
  tab-active:
    textColor: "{colors.ink}"
  spine:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    typography: "{typography.spine}"
    height: "48px"
  status-mark:
    backgroundColor: "{colors.ink-green}"
    rounded: "{rounded.hairline}"
    size: "10px"
  toast:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.sm}"
    padding: "12px 16px"
  toast-error:
    backgroundColor: "{colors.ink-red}"
  photo-tag:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    padding: "2px 6px"
---

# Design System: Gatefold

## Overview

**Creative North Star: "The Record-Shop Back Room"**

The Gatefold web UI is a quiet back room behind a colourful shop window. The frame is the window. The UI is white paper, black type and black rules. The photos and the panel previews carry all the colour. The UI gives them no competition.

The grammar comes from a record crate. Accounts are record spines in a stack. Each photo has a catalogue number (GF-0001). The refresh speed control is a 33⅓ / 45 / 78 switch. The brand mark is a record half out of its sleeve. A small record turns at the chosen speed while the panel refreshes. The type is Archivo in condensed widths for names and numbers. This gives the look of a printed sleeve or a shop label.

The density is calm and phone first. Controls are 44 px tall or more. Black rules separate the sections. There are no cards. The UI rejects the warm paper of Paperphase. It also rejects a dark streaming-app shell. This DESIGN.md is for the owner web UI only. The panel layouts (`crates/gatefold-render`) are a different world. They are out of scope here.

**Key Characteristics:**
- White ground, black type, black rules. No tint, no warm paper, no dark mode.
- Panel inks appear only as small solid marks, with two documented exceptions.
- Condensed, heavy Archivo for catalogue numbers, record spines and speeds.
- Flat at rest. The panel preview is the one lifted object.
- Square corners (2 px) on all controls.

## Colors

The palette is black and white plus four panel inks. The inks are for status, not for decoration.

### Primary
- **Record Black** (ink): all text, rules, borders, filled primary buttons, the selected segment, the toast and the brand mark. It is a near-black, not pure black.

### Secondary
- **Status Green** (ink-green): the "ok" status mark. The Now screen shows it when the frame shows your photos.
- **Status Yellow** (ink-yellow): the "busy" status mark (preparing, refreshing, connecting). It also fills the label of the turning refresh record. The yellow mark has a thin dark inset edge (35 % black) so that it shows on white.
- **Signal Red** (ink-red): the "error" status mark. Red is also the colour of error notices and of delete (see the rule below).
- **Focus Blue** (ink-blue): the focus ring and the text caret only.

### Neutral
- **Sleeve White** (paper): the page ground, input fields, secondary buttons, the tab bar and the record spines.
- **Inner Sleeve** (paper-2): empty picture wells, hover on secondary controls, the disabled button and the skeleton loader.
- **Pencil Grey** (mute): secondary text, help text, inactive tabs, future spines.
- **Hairline Grey** (hair): thin row dividers, progress tracks, the border of unselected choices.

### Named Rules

**The Window Rule.** The UI is black and white. The photos and the panel previews carry all the colour. Do not tint a surface, a heading or a button with a panel ink.

**The Small Mark Rule.** A panel ink appears only as a small solid mark. The marks are the 10 px status square and the round label in the brand mark and the refresh record. There are exactly two exceptions. Blue is the focus ring and the caret, for accessibility. Red is for error notices: the border of an error notice, the error toast, error text and an invalid field. Red is also for the delete button and its filled red confirm step.

**The Words Too Rule.** A status mark never stands alone. Each mark has words next to it, or an `aria-label`.

## Typography

**Display Font:** Archivo variable (weight 100 to 900, width 62 % to 125 %), with system-ui and sans-serif as fallback. It is self-hosted under the OFL.
**Body Font:** Archivo at 100 % width.
**Label/Mono Font:** Archivo for labels. Only the command text on the setup screen uses a system monospace stack (ui-monospace, SF Mono, Menlo).

**Character:** One family in many widths. The condensed, heavy cuts read as sleeve print and catalogue stamps. The normal width reads as plain shop notes. Tabular figures are on everywhere, so numbers do not move when they change.

### Hierarchy
- **Display** (800, 68 % width, 2.75rem to 3.5rem fluid, line-height 0.9): the catalogue number of the photo on the frame, on the Now screen.
- **Headline** (800, 75 % width, 2.125rem, line-height 1.05, uppercase): the screen title (Services, Settings, Photos).
- **Title** (800, 75 % width, 1.4375rem, uppercase): section titles and the empty-frame title.
- **Title small** (800, 75 % width, 1.1875rem, sentence case): sub-sections.
- **Catalogue** (800, 68 % width, 1.4375rem, line-height 1): the GF number under each photo tile.
- **Spine** (800, 72 % width, 1.1875rem, 0.04em tracking, uppercase): the service name on a record spine.
- **RPM** (800, 70 % width, 1.75rem): the 33⅓ / 45 / 78 figures in the speed switch. The ⅓ shows at half size, raised.
- **Body** (400, 1rem, line-height 1.45, max 65ch): all running text. Field labels and button text use weight 600 to 650.
- **Body small** (400, 0.875rem): help text, sub-titles, counts.
- **Label** (600, 85 % width, 0.875rem, 0.06em tracking, uppercase): the term column of a credits list (Next photo, Last refresh).
- **Caption** (650, 0.8125rem, 0.06em tracking, uppercase): preview captions (Landscape, Portrait). The mobile tab labels use the same size at weight 600, sentence case.
- **Wordmark** (800, 112 % width, 1rem, 0.14em tracking, uppercase): the GATEFOLD name in the top bar. It is the one wide cut.

### Named Rules

**The Sleeve Print Rule.** Names and numbers that identify a thing (catalogue numbers, spines, speeds, titles) use weight 800 at 68 % to 75 % width. Running text stays at 100 % width. Do not set running text condensed.

**The Steady Figures Rule.** Tabular figures are always on. A countdown or a count must not change width when it updates.

## Layout

The UI is phone first. On a phone, a fixed tab bar (64 px plus the safe-area inset) holds Now, Photos, Services and Settings at the bottom. Each tab has a 24 px icon over a 0.8125rem label. At 900 px and wider, the tabs move into a sticky top bar as a row of icon-and-label links (20 px icons, 0.875rem labels). The bottom bar goes away.

Content sits in one column with a maximum width of 1120 px (1320 px on the Now screen). The page padding is 16 px on a phone and 32 px on a desktop. The spacing scale is 4, 8, 12, 16, 24, 32 and 48 px. Settings groups are 48 px apart. Items in a group are 24 px apart.

- **Now, phone:** the panel preview at full width in its real aspect. The aspect is the shape of the panel: 4 : 3 landscape on the 13.3" panel, or 3 : 4 portrait to a maximum of 460 px. The status words, the catalogue number, the credits list and the actions are under it.
- **Now, desktop:** two columns, the preview at about 2 : 1 against a label block of at least 300 px.
- **Photos:** a grid of 2 columns, then 3 at 600 px, 4 at 900 px and 5 at 1100 px. Each tile is the picture in its real aspect, with the catalogue number and file name under it.
- **Photo detail:** one column on a phone. At 900 px and wider, the crop tool is on the left and the head and controls are on the right (1.4 : 1).
- **Settings:** at 900 px and wider, each group has a 260 px heading column and a body column, to a maximum width of 960 px.
- **Settings on a smaller panel:** the page shows only the groups that the panel has. A panel with one speed has no Refresh speed group. A small panel has four layouts for music, so the picker in "Now-playing layout" shows four cards. Tour Bill and Centre Label have a drawing and a description for their small arrangement. The help text of the group gives the number of layouts. The groups "Audiobook and podcast layout" and "Film and TV layout" show only the layouts that the panel has. Audiobooks have Listing and Standard. Podcasts have Admit One, Listing and Standard. Films and TV have Tube and Standard. Tube has a drawing for its small arrangement, and the cards have descriptions for a small panel. Series mode is in the "Film and TV layout" group. If a layout setting is one that the panel does not have, the Standard card is the selected card.

## Elevation & Depth

The system is flat. Black rules and borders give the structure. There are no cards with shadows. Two objects have a shadow, and each has one job. The panel preview has a soft two-layer lift, so that it reads as a physical frame on a wall. The toast has a shadow, so that it floats over the content.

### Shadow Vocabulary
- **Frame lift** (`box-shadow: 0 1px 2px rgb(20 20 19 / 0.08), 0 10px 30px rgb(20 20 19 / 0.12)`): the Now panel preview only.
- **Toast float** (`box-shadow: 0 6px 20px rgb(20 20 19 / 0.25)`): the toast only.
- **Crop veil** (`box-shadow: 0 0 0 100vmax rgb(255 255 255 / 0.62)`): this is not depth. It whitens the part of the photo that is outside the crop window.
- **Inset rule** (`box-shadow: inset 0 0 0 1.5px var(--ink)`): a second border on a selected layout card or swatch, and the outline of the "off" mark. It is a border, not a lift.

### Named Rules

**The One Lifted Object Rule.** The panel preview is the one object that lifts off the page. Do not give a shadow to a card, a list or a button.

## Shapes

All controls have almost square corners (2 px). Status marks have 1 px corners. The switch track (14 px) and its knob (round) are the only round shapes in the controls. The record artwork (the brand mark, the refresh record) is round, as records are.

Borders have three weights. A 1 px black rule is for a frame, a tile picture and a spine. A 1.5 px black border is for a button, a field, a segmented control and a notice. A 2 px black rule is the top of a section (credits, settings groups, photo sections, photo counts). The crate has a 2 px border with a 6 px top edge, like the front of a crate. Photo previews have a 1 px black border and are never rounded.

## Components

### Buttons
Solid and plain, like a shop label.
- **Shape:** almost square (2 px), with a 1.5 px border, 44 px high minimum, 16 px side padding, weight 650. An icon is 20 px.
- **Primary:** Record Black fill, white text. Hover goes to a lighter black (#2e2e2e). Active moves the button down 1 px.
- **Secondary:** white fill with a black border and black text. Hover goes to Inner Sleeve.
- **Danger:** white fill with a red border and red text. The first tap changes it to the confirm step: a filled red button with white text that says "Delete it. This cannot be undone".
- **Disabled:** Inner Sleeve fill, a Hairline Grey border, Pencil Grey text.
- **Busy:** the UI disables the button and changes its text to the action in words (for example, "Asking the frame").
- **Link button:** underlined black text with no box, 44 px high, for Back and small actions.
- **Focus:** a 2 px Focus Blue outline, 2 px out.

### Segmented control and the speed switch
A row of options in one 1.5 px black box, with 1 px black rules between them. The selected option is a black fill with white text. Hover is Inner Sleeve. Focus is a 2 px blue outline inside the option. The refresh speed switch is this control. Each option has three stacked lines: the RPM figure, a word (Best colour, Balanced, Fastest) and the time in seconds. A panel with one speed has no speed switch, and Settings does not show the Refresh speed group.

### Inputs / Fields
- **Style:** white fill, 1.5 px black border, 2 px corners, 44 px high, 12 px side padding. A select has a black chevron at the right.
- **Focus:** a 2 px Focus Blue outline, 1 px out. The caret is blue.
- **Error / Disabled:** an invalid field has a red border, with red error text (0.875rem, 600) under it.
- **Switch:** a 48 × 28 px track with a 1.5 px black border. Off is a white track with a black knob. On is a black track with a white knob.
- **Choice and layout cards:** a 1.5 px Hairline Grey border that goes black on hover and when selected. A selected layout card also has a black inset rule and a tick icon.

### Navigation
The tab bar has a 1 px black rule on its top edge (on a phone) and a white ground. Inactive tabs are Pencil Grey. The active tab is black, its icon stroke is heavier (2.25), and its label has a 2 px underline. The top bar has a 1 px black rule under it. It holds the wordmark and, when the frame cannot be reached, a yellow mark with the words "Connecting to the frame".

### Icons
One set, drawn for Gatefold: 24 × 24 grid, 1.75 stroke, round caps and joins, in the current text colour. The tab icons show a frame on a hook, a stack of prints, record spines in a crate, and two faders.

### Status mark
A 10 px solid square with 1 px corners. Green is ok, yellow is busy, red is error. An outlined white square (1.5 px black inset) is off or empty. The mark always has words next to it.

### Notices and toasts
- **Notice:** a 1.5 px black box with 12 px by 16 px padding, a status mark and the message. An error notice has a red border.
- **Toast:** a black box with white text (0.875rem, 600), at the bottom centre above the tab bar. It slides up 8 px and fades in (220 ms). An error toast has a red fill.

### Record crate (signature)
The Services screen shows accounts as record spines in a crate. The crate is a list in a 2 px black box with a 6 px top edge and 12 px padding. Each spine is 48 px high with a 1 px black border. At the left, a 1 px rule cuts off a 36 px slot number. Then come the service name in the Spine type and a short description. Future spines (not linked yet) are Pencil Grey, border included.

### Panel preview and refresh band (signature)
The Now screen shows the panel as a framed picture. It has a 1 px black border, the frame lift, an Inner Sleeve ground and the real panel aspect. During a refresh, a white band with a black top rule shows at the bottom of the frame. The band holds a turning record, the words "GF-0012 next · about 14 s" and a 4 px black progress bar on a grey track. The record turns once per period of the chosen speed (1.8 s at 33⅓, 1.33 s at 45, 0.77 s at 78). With reduced motion, the record and the bar do not move.

### Photo tile (signature)
The picture in its real aspect, with a 1 px black border on an Inner Sleeve well. The catalogue number and the file name are under it. Hover adds a 2 px black outline, 2 px out, and underlines the catalogue number. A black tag "On the frame" marks the photo that is on the panel. A white tag "Off" marks a photo that the owner turned off. That picture shows grey at 35 % opacity.

## Do's and Don'ts

### Do:
- **Do** keep every surface white (#ffffff) or Inner Sleeve (#f2f2f2), with black type and black rules.
- **Do** show status as a 10 px ink mark with words next to it.
- **Do** use Focus Blue for the focus ring on every control (2 px outline).
- **Do** use red for error notices and for delete, and use a two-step confirm with a filled red second step.
- **Do** give every photo a catalogue number (GF-0001) in the Catalogue type.
- **Do** keep controls 44 px high or more, with 2 px corners.
- **Do** show panel previews and photo tiles in their real panel aspect. It comes from the size of the panel (`--panel-w` and `--panel-h`): 4 : 3 or 3 : 4 on the 13.3" panel.
- **Do** stop the refresh record and the progress bar when the user prefers reduced motion.

### Don't:
- **Don't** use a panel ink as a fill for a surface, a heading, a primary button or a large area. The filled red confirm step and the error toast are the two red fills.
- **Don't** use the warm paper of Paperphase or a dark streaming-app shell.
- **Don't** give a card, a list or a button a shadow. Only the panel preview and the toast have one.
- **Don't** round the corners of a photo or a panel preview.
- **Don't** set running text in a condensed width.
- **Don't** use this system for the panel layouts in `crates/gatefold-render`. They are a different world.

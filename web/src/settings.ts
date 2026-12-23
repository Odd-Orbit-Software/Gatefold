// Settings: frame, slideshow, quiet hours, buttons, refresh speed, layout, colour,
// password, API tokens.

import { api, type UpdateView, type AudiobookLayout, type ButtonAction, type ButtonLetter, type DitherMode, type Layout, type Orientation, type PodcastLayout, type Settings, type VideoLayout, type Speed } from './api';
import { data, setSettings, stopLive } from './data';
import { h, replace, svg, type Child } from './dom';
import { DITHER, agoText, inkCount, intervalText, panelSpeeds, plural } from './format';
import { icons } from './icons';
import { copyRow } from './services';
import { button, busy, mark, segmented, toast, type Screen } from './ui';

type Patch = { [K in keyof Settings]?: Settings[K] extends object ? Partial<Settings[K]> : Settings[K] };

const INTERVALS = [2, 5, 10, 15, 30, 60, 120, 240, 480, 720, 1440];

/** Small drawings of the now-playing layouts for music, in the panel inks. */
// The art of the two layouts that each kind of media has.
const RISO_ART = `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="9" y="8" width="34" height="34" fill="none" stroke="#c3312d" stroke-width="3"/><rect x="7" y="6" width="34" height="34" fill="#2747b3"/><rect x="47" y="9" width="27" height="7" fill="#c3312d"/><rect x="47" y="19" width="22" height="7" fill="#2747b3"/><rect x="47" y="33" width="18" height="2.5" fill="#141414"/><rect x="7" y="48" width="40" height="2.5" fill="#141414"/></svg>`;
const STANDARD_ART = `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#262a33"/><rect x="0" y="0" width="80" height="60" fill="#2747b3" opacity="0.25"/><rect x="25" y="6" width="30" height="30" fill="#e6c02a"/><rect x="28" y="9" width="24" height="24" fill="#c3312d" opacity="0.6"/><rect x="22" y="42" width="36" height="4" fill="#fff"/><rect x="28" y="49" width="24" height="2.5" fill="#fff" opacity="0.7"/></svg>`;

const LAYOUTS: { value: Layout; name: string; desc: string; art: string }[] = [
  {
    value: 'tour-bill',
    name: 'Tour Bill',
    desc: 'A gig poster: one ink from the cover, a huge title, and the queue as tour dates.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#c3312d"/><rect x="6" y="6" width="30" height="30" fill="#141414"/><rect x="9" y="9" width="24" height="24" fill="#e6c02a"/><rect x="40" y="7" width="34" height="9" fill="#fff"/><rect x="40" y="19" width="26" height="9" fill="#fff"/><rect x="6" y="42" width="44" height="3" fill="#141414"/><rect x="6" y="48" width="36" height="3" fill="#fff"/><rect x="6" y="54" width="30" height="2.5" fill="#fff" opacity="0.7"/></svg>`,
  },
  {
    value: 'centre-label',
    name: 'Centre Label',
    desc: 'A record half out of its sleeve, with grooves and a shine. The title is very large, with the artist and the next track under two rules.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><rect x="42" y="38" width="34" height="1.500" fill="#141414"/><rect x="38" y="47" width="38" height="1.500" fill="#141414"/><circle cx="40" cy="31" r="18" fill="#141414"/><circle cx="40" cy="31" r="15" fill="none" stroke="#fff" stroke-width="0.400"/><circle cx="40" cy="31" r="12.500" fill="none" stroke="#fff" stroke-width="0.400"/><circle cx="40" cy="31" r="10" fill="none" stroke="#fff" stroke-width="0.400"/><path d="M45 25 L52.500 16.500 L55.500 19.500 L46.500 26.500 Z" fill="#fff"/><circle cx="40" cy="31" r="7" fill="#c3312d"/><circle cx="40" cy="31" r="1" fill="#e6c02a"/><rect x="3" y="12" width="38" height="38" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="5" y="14" width="34" height="34" fill="#2747b3" stroke="#141414" stroke-width="0.800"/><rect x="62" y="12" width="14" height="6" fill="#141414"/><rect x="58" y="21" width="18" height="6" fill="#141414"/><rect x="64" y="30" width="12" height="5" fill="#141414"/><rect x="56" y="41.500" width="20" height="3" fill="#141414"/><rect x="50" y="50.500" width="26" height="3" fill="#141414"/><rect x="3" y="4" width="14" height="4" fill="#c3312d" stroke="#141414" stroke-width="0.600"/><rect x="66" y="4" width="10" height="4" fill="#2c7a41" stroke="#141414" stroke-width="0.600"/></svg>`,
  },
  {
    value: 'riso-print',
    name: 'Riso Print',
    desc: 'Spot inks on white. The cover frame is a little out of register.',
    art: RISO_ART,
  },
  {
    value: 'standard',
    name: 'Standard',
    desc: 'The cover in the centre on a dark blur, with the title below.',
    art: STANDARD_ART,
  },
  {
    value: 'cassette',
    name: 'Cassette and case',
    desc: 'The cover as the card in a clear cassette case, with the tape out beside it.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#c3312d"/><path d="M6 12 L30 7 V49 L6 54 Z" fill="#fff" stroke="#141414" stroke-width="1.2"/><path d="M10 15 L27 11.5 V33 L10 36 Z" fill="#2747b3"/><rect x="36" y="13" width="34" height="6" fill="#fff"/><rect x="36" y="22" width="22" height="3" fill="#fff"/><rect x="54" y="5" width="20" height="5" fill="#e6c02a"/><rect x="36" y="31" width="40" height="24" rx="2" fill="#141414"/><rect x="39" y="34" width="34" height="14" fill="#fff"/><rect x="46" y="39" width="20" height="6" rx="1" fill="#141414"/><circle cx="50" cy="42" r="2" fill="#c3312d"/><circle cx="62" cy="42" r="2" fill="#c3312d"/></svg>`,
  },
  {
    value: 'mixtape',
    name: 'Mixtape',
    desc: 'A home-made tape: the cover, a yellow label, and the queue as the track list on ruled paper.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="8" y="4" width="64" height="7" fill="#141414"/><rect x="8" y="15" width="28" height="28" fill="#2747b3" stroke="#141414" stroke-width="1"/><rect x="42" y="15" width="30" height="12" rx="1.5" fill="#141414"/><rect x="44" y="17" width="26" height="8" fill="#e6c02a"/><rect x="42" y="24" width="30" height="19" fill="#fff" stroke="#141414" stroke-width="1"/><path d="M42 30 H72 M42 34 H72 M42 38 H72" stroke="#2747b3" stroke-width="0.6"/><path d="M48 24 V43" stroke="#c3312d" stroke-width="0.6"/><rect x="50" y="28" width="14" height="1.8" fill="#141414"/><rect x="50" y="32" width="11" height="1.8" fill="#141414"/><circle cx="69" cy="27" r="3.5" fill="none" stroke="#c3312d" stroke-width="1"/><rect x="62" y="40" width="12" height="5" fill="#2c7a41"/><rect x="8" y="47" width="30" height="3.5" fill="#141414"/><rect x="8" y="53" width="22" height="3.5" fill="#141414"/></svg>`,
  },
  {
    value: 'tape-deck',
    name: 'Tape deck',
    desc: 'The tape behind the door of a deck. The lit key shows play or pause.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="5" y="9" width="30" height="30" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="5" y="5" width="16" height="4" fill="#c3312d"/><rect x="40" y="8" width="34" height="6" fill="#fff"/><rect x="40" y="17" width="22" height="3" fill="#fff"/><rect x="40" y="26" width="35" height="29" rx="1.5" fill="none" stroke="#fff" stroke-width="1"/><rect x="42.5" y="28.5" width="30" height="14" rx="1" fill="#fff" opacity="0.5"/><rect x="47" y="34" width="21" height="6" rx="1" fill="#141414"/><circle cx="52" cy="37" r="2" fill="#c3312d"/><circle cx="63" cy="37" r="2" fill="#c3312d"/><path d="M40 45 H75" stroke="#fff" stroke-width="1"/><rect x="43" y="48" width="5" height="4.5" fill="#141414"/><rect x="49.5" y="48" width="5" height="4.5" fill="#2c7a41"/><rect x="56" y="48" width="5" height="4.5" fill="#141414"/><rect x="62.5" y="48" width="5" height="4.5" fill="#141414"/><rect x="69" y="48" width="5" height="4.5" fill="#141414"/></svg>`,
  },
];

/**
 * A small panel (7.3" and smaller) draws these layouts in a different
 * arrangement, so each has its own drawing and its own description.
 */
const SMALL_LAYOUTS: Partial<Record<Layout, { desc: string; art: string }>> = {
  'tour-bill': {
    desc: 'A gig poster: one ink from the cover, and a huge title across the frame. The album and the next track are beside the cover.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#c3312d"/><rect x="6" y="6" width="62" height="10" fill="#fff"/><rect x="6" y="20" width="26" height="26" fill="#2747b3"/><rect x="36" y="20" width="30" height="5" fill="#e6c02a"/><rect x="36" y="31" width="9" height="2" fill="#fff"/><rect x="36" y="35" width="26" height="3" fill="#fff"/><rect x="36" y="41" width="9" height="2" fill="#fff"/><rect x="36" y="45" width="18" height="3" fill="#fff"/><rect y="50" width="80" height="10" fill="#141414"/><rect x="6" y="53.5" width="22" height="3" fill="#fff"/></svg>`,
  },
  'centre-label': {
    desc: 'A record half out of its sleeve, with grooves and a shine. The title is very large below it, with the artist under a rule.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><circle cx="38" cy="20" r="15" fill="#141414"/><circle cx="38" cy="20" r="12.5" fill="none" stroke="#fff" stroke-width="0.4"/><circle cx="38" cy="20" r="10" fill="none" stroke="#fff" stroke-width="0.4"/><path d="M43 14.5 L49 8 L51.5 10.5 L44.5 16 Z" fill="#fff"/><circle cx="38" cy="20" r="6" fill="#c3312d"/><circle cx="38" cy="20" r="1" fill="#e6c02a"/><rect x="5" y="4" width="32" height="32" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="7" y="6" width="28" height="28" fill="#2747b3" stroke="#141414" stroke-width="0.8"/><rect x="61" y="4" width="14" height="4.5" fill="#2c7a41" stroke="#141414" stroke-width="0.6"/><rect x="57" y="11" width="18" height="4.5" fill="#c3312d" stroke="#141414" stroke-width="0.6"/><rect x="17" y="40" width="58" height="9" fill="#141414"/><rect x="5" y="51" width="70" height="1.2" fill="#141414"/><rect x="41" y="54" width="34" height="3" fill="#141414"/></svg>`,
  },
  'riso-print': {
    desc: 'Spot inks on white. The cover frame is a little out of register, and the title changes ink at each line.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="8" y="10" width="38" height="38" fill="#2747b3"/><rect x="6" y="8" width="38" height="38" fill="none" stroke="#c3312d" stroke-width="1.5"/><rect x="50" y="8" width="16" height="2" fill="#141414"/><rect x="50" y="14" width="24" height="7" fill="#2747b3"/><rect x="50" y="23" width="19" height="7" fill="#c3312d"/><rect x="50" y="34" width="20" height="3" fill="#141414"/><rect x="50" y="45" width="7" height="3" fill="#2747b3"/><rect x="59" y="45.5" width="13" height="2" fill="#141414"/></svg>`,
  },
  standard: {
    desc: 'The cover on a dark blur of the cover. The title and the artist are below it, or beside it on a wide frame.',
    art: STANDARD_ART,
  },
  cassette: {
    desc: 'The cover as the card of a cassette case, with the artist and the album on the card. The title is beside it, above a cassette.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#c3312d"/><rect x="5" y="5" width="28" height="50" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="5" y="5" width="28" height="28" fill="#2747b3" stroke="#141414" stroke-width="1"/><rect x="8" y="38" width="18" height="3" fill="#141414"/><rect x="8" y="45" width="13" height="2.5" fill="#141414"/><rect x="38" y="5" width="15" height="4.5" fill="#e6c02a" stroke="#141414" stroke-width="0.6"/><rect x="55" y="5" width="12" height="4.5" fill="#141414"/><rect x="38" y="14" width="34" height="7" fill="#fff"/><rect x="38" y="24" width="24" height="2.5" fill="#fff"/><rect x="38" y="33" width="36" height="22" rx="2" fill="#fff" stroke="#141414" stroke-width="1.2"/><rect x="41" y="36" width="30" height="4" fill="#e6c02a"/><rect x="46" y="43" width="20" height="7" rx="1" fill="#141414"/><circle cx="51" cy="46.5" r="2" fill="#2747b3"/><circle cx="61" cy="46.5" r="2" fill="#2747b3"/></svg>`,
  },
  mixtape: {
    desc: 'A home-made tape: the cover and the title, and the queue as a numbered track list on ruled paper.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><rect x="5" y="5" width="27" height="27" fill="#2747b3" stroke="#141414" stroke-width="1"/><rect x="5" y="37" width="27" height="6" fill="#141414"/><rect x="5" y="47" width="18" height="3" fill="#141414"/><rect x="37" y="5" width="38" height="50" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="41" y="9" width="16" height="3" fill="#141414"/><path d="M37 23 H75 M37 31 H75 M37 39 H75 M37 47 H75" stroke="#2747b3" stroke-width="0.6"/><path d="M46 15 V47" stroke="#c3312d" stroke-width="0.6"/><path d="M40 17.500 L43 19.500 L40 21.500 Z" fill="#c3312d"/><rect x="49" y="18" width="20" height="3" fill="#141414"/><rect x="49" y="26" width="14" height="3" fill="#141414"/><rect x="49" y="34" width="17" height="3" fill="#141414"/><rect x="60" y="49" width="12" height="4" fill="#2c7a41"/></svg>`,
  },
  'tape-deck': {
    desc: 'The cover and the title above the keys of a tape deck. The lit key shows play or pause.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="5" y="5" width="32" height="32" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="42" y="7" width="32" height="7" fill="#fff"/><rect x="42" y="17" width="24" height="7" fill="#fff"/><rect x="42" y="28" width="20" height="3" fill="#fff"/><rect x="42" y="34" width="13" height="2.5" fill="#fff"/><rect y="42" width="80" height="18" fill="#141414"/><rect x="5" y="48" width="12" height="8" rx="1" fill="none" stroke="#fff" stroke-width="1"/><rect x="19.500" y="48" width="12" height="8" rx="1" fill="#2c7a41"/><rect x="34" y="48" width="12" height="8" rx="1" fill="none" stroke="#fff" stroke-width="1"/><rect x="48.500" y="48" width="12" height="8" rx="1" fill="none" stroke="#fff" stroke-width="1"/><rect x="63" y="48" width="12" height="8" rx="1" fill="none" stroke="#fff" stroke-width="1"/></svg>`,
  },
};

/**
 * The Tube. On a small panel, the labels are on the floor and the text is
 * above the line of the floor.
 */
const TUBE_ART = (tagY: number, textY: number) =>
  `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect y="43" width="80" height="17" fill="#c3312d"/><path d="M27 6 L34 19 M42 11 L36 19" stroke="#141414" stroke-width="1.6"/><path d="M27 6 L34 19 M42 11 L36 19" stroke="#2747b3" stroke-width="0.7"/><rect x="5" y="23" width="4" height="19" rx="1.5" fill="#141414"/><rect x="7" y="19" width="39" height="27" rx="2" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="8" y="21" width="3" height="24" fill="#141414"/><rect x="11" y="21" width="1.6" height="24" fill="#c3312d"/><rect x="13.500" y="21" width="31" height="23.500" rx="1.500" fill="#2747b3" stroke="#141414" stroke-width="0.8"/><rect x="15.500" y="23" width="20" height="19.500" rx="3" fill="#2c7a41" stroke="#141414" stroke-width="1.6"/><circle cx="40.300" cy="26" r="2" fill="#fff" stroke="#141414" stroke-width="0.8"/><circle cx="40.300" cy="31.500" r="2" fill="#fff" stroke="#141414" stroke-width="0.8"/><path d="M38 36 H42.600 M38 38 H42.600 M38 40 H42.600" stroke="#141414" stroke-width="0.9"/><path d="M12 46 L11 49 M42 46 L43 49" stroke="#141414" stroke-width="1.6"/><g transform="translate(0 ${textY})"><rect x="50" y="20" width="26" height="9" fill="#141414"/><rect x="50" y="32" width="19" height="6" fill="#e6c02a" stroke="#141414" stroke-width="0.8"/><rect x="50" y="41" width="12" height="3" fill="#141414"/><rect x="64" y="40.500" width="5" height="4" fill="#c3312d"/></g><rect x="52" y="${tagY}" width="14" height="5" fill="#fff" stroke="#141414" stroke-width="0.8"/><rect x="66" y="${tagY}" width="10" height="5" fill="#141414"/></svg>`;

const LISTING_ART = (slab: string) =>
  `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="4" y="4" width="40" height="40" fill="#2747b3"/><rect x="48" y="4" width="28" height="6" fill="${slab}"/><rect x="48" y="14" width="26" height="6" fill="#141414"/><rect x="48" y="23" width="18" height="6" fill="#141414"/><rect x="48" y="33" width="28" height="1.5" fill="#141414"/><rect x="48" y="37" width="20" height="3" fill="#141414"/><rect y="49" width="80" height="11" fill="#141414"/><rect x="4" y="52" width="16" height="4" fill="#fff"/></svg>`;

/** Small drawings of the spoken-word layouts. */
const AUDIOBOOK_LAYOUTS: { value: AudiobookLayout; name: string; desc: string; art: string }[] = [
  {
    value: 'listing',
    name: 'Listing',
    desc: 'A radio-guide listing: the series and part, a large title, then who reads it and who wrote it.',
    art: LISTING_ART('#c3312d'),
  },
  {
    value: 'shelf',
    name: 'Off the shelf',
    desc: 'The book in front of a shelf of other books from your library, with OFF THE SHELF behind them.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="4" y="5" width="9" height="16" fill="#141414"/><rect x="16" y="5" width="9" height="16" fill="#141414"/><rect x="28" y="5" width="9" height="16" fill="#141414"/><rect x="42" y="5" width="9" height="16" fill="#141414"/><rect x="54" y="5" width="9" height="16" fill="#141414"/><rect x="66" y="5" width="9" height="16" fill="#141414"/><rect x="3" y="50" width="74" height="2.500" rx="1.200" fill="#141414"/><rect x="7" y="20" width="7" height="31" rx="1" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="14" y="16" width="7" height="35" rx="1" fill="#c3312d" stroke="#141414" stroke-width="1"/><rect x="21" y="19" width="7" height="32" rx="1" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="28" y="20" width="7" height="31" rx="1" fill="#2c7a41" stroke="#141414" stroke-width="1"/><rect x="35" y="19" width="7" height="32" rx="1" fill="#141414" stroke="#141414" stroke-width="1"/><rect x="45" y="14" width="27" height="42" rx="1.500" fill="#fff" stroke="#141414" stroke-width="1.200"/><rect x="50" y="18" width="18" height="4" fill="#141414"/><rect x="51" y="25" width="16" height="16" fill="#2c7a41" stroke="#141414" stroke-width="0.600"/><rect x="49" y="44" width="20" height="1" fill="#141414"/><rect x="51" y="47" width="16" height="3" fill="#141414"/><rect x="49" y="52" width="20" height="1" fill="#141414"/></svg>`,
  },
  {
    value: 'library',
    name: 'Library book',
    desc: 'A library book with its card on the cover. The card has the credits and a due date stamp.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><path d="M12 19 L40 9 L62 38 L30 49 Z" fill="#2747b3" stroke="#141414" stroke-width="1"/><path d="M17 20 L38 12.5 L49 27 L28 35 Z" fill="#fff"/><path d="M12 19 L30 49 L29.5 54 L11.5 23 Z" fill="#2747b3" stroke="#141414" stroke-width="1"/><path d="M30 49 L62 38 L62 43 L29.5 54 Z" fill="#fff" stroke="#141414" stroke-width="1"/><path d="M44 16 L62 19 L58 42 L40 39 Z" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="46" y="20" width="12" height="3" fill="#141414" transform="rotate(9 46 20)"/><rect x="45" y="31" width="12" height="6" fill="none" stroke="#c3312d" stroke-width="1" transform="rotate(5 45 31)"/><rect x="4" y="3" width="20" height="5" fill="#fff" stroke="#2747b3" stroke-width="1"/><rect x="56" y="3" width="20" height="5" fill="#fff" stroke="#c3312d" stroke-width="1"/></svg>`,
  },
  {
    value: 'paperback',
    name: 'Paperback',
    desc: 'A paperback with stickers on its cover, and the title and the credits large beside it.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><path d="M5 6 L9 4.5 L9 55.5 L5 53.5 Z" fill="#141414"/><path d="M9 4.5 L37 6 L37 52.5 L9 55.5 Z" fill="#2c7a41" stroke="#141414" stroke-width="1"/><rect x="25" y="9" width="10" height="6" fill="#fff" stroke="#c3312d" stroke-width="1" transform="rotate(-4 30 12)"/><circle cx="32" cy="32" r="4.5" fill="#c3312d"/><rect x="43" y="14" width="30" height="6" fill="#141414"/><rect x="43" y="23" width="22" height="6" fill="#141414"/><rect x="43" y="34" width="32" height="1.2" fill="#141414"/><rect x="43" y="38" width="18" height="3.5" fill="#141414"/><rect x="43" y="45" width="32" height="1.2" fill="#141414"/><rect x="43" y="49" width="20" height="3.5" fill="#141414"/><rect x="57" y="4" width="18" height="5" fill="#2747b3"/></svg>`,
  },
  {
    value: 'open-book',
    name: 'Open book',
    desc: 'The book open at its title page, with a ribbon. The cover is a plate on the left page.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2c7a41"/><rect x="5" y="6" width="70" height="46" rx="1" fill="#141414"/><rect x="6.5" y="7.5" width="67" height="43" fill="#fff"/><rect x="11" y="12" width="24" height="34" fill="#2747b3" stroke="#141414" stroke-width="0.6"/><path d="M39.5 7.5 V50.5" stroke="#141414" stroke-width="0.8"/><path d="M41 5.5 H44.5 V56 L42.750 54 L41 56 Z" fill="#c3312d" stroke="#141414" stroke-width="0.6"/><rect x="51" y="14" width="18" height="1.5" fill="#141414"/><rect x="49" y="19" width="22" height="5" fill="#141414"/><rect x="52" y="26" width="16" height="5" fill="#141414"/><rect x="56" y="34" width="8" height="0.8" fill="#141414"/><rect x="50" y="38" width="20" height="2.5" fill="#141414"/></svg>`,
  },
  {
    value: 'riso-print',
    name: 'Riso Print',
    desc: 'Spot inks on white. The cover keeps its shape in a frame that is a little out of register. The title is large, with the author, the series and the reader.',
    art: RISO_ART,
  },
  {
    value: 'standard',
    name: 'Standard',
    desc: 'The cover in the centre on a dark blur, with the title below. The author is under the title.',
    art: STANDARD_ART,
  },
];

const PODCAST_LAYOUTS: { value: PodcastLayout; name: string; desc: string; art: string }[] = [
  {
    value: 'ticket',
    name: 'Admit One',
    desc: 'An admission ticket. The stub shows the episode number, or the date when the show has no numbers.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><rect x="4" y="6" width="72" height="48" fill="#fff" stroke="#141414" stroke-width="1"/><path d="M24 8 V52" stroke="#141414" stroke-width="1" stroke-dasharray="2 2"/><rect x="9" y="20" width="10" height="16" fill="#141414"/><rect x="28" y="10" width="20" height="20" fill="#2c7a41"/><rect x="51" y="12" width="20" height="5" fill="#141414"/><rect x="28" y="36" width="40" height="6" fill="#141414"/><rect x="28" y="46" width="44" height="1" fill="#141414"/></svg>`,
  },
  {
    value: 'listing',
    name: 'Listing',
    desc: 'The same listing as for audiobooks: the show and the episode number, a large title, the publisher and the date.',
    art: LISTING_ART('#2747b3'),
  },
  {
    value: 'on-air',
    name: 'On air',
    desc: 'A studio light box, a microphone and the show art in a frame. The light is on when the episode plays.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><path d="M5 6 H25 V16 H5 Z" fill="#c3312d" stroke="#141414" stroke-width="1"/><rect x="7.500" y="8.500" width="15" height="5" fill="#e6c02a"/><rect x="33" y="5" width="6" height="15" rx="3" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="32" y="13" width="8" height="2.500" fill="#c3312d"/><path d="M36 20 V25 M31 25.500 H41" stroke="#141414" stroke-width="1.500"/><rect x="47" y="4" width="28" height="28" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="50" y="7" width="22" height="22" fill="#2c7a41"/><rect x="5" y="34" width="24" height="2" fill="#fff"/><rect x="5" y="39" width="62" height="8" fill="#fff"/><rect x="5" y="51" width="34" height="2.500" fill="#fff"/></svg>`,
  },
  {
    value: 'archive-tape',
    name: 'Archive tape',
    desc: 'An open-reel tape and its box. A typed label on the box shows the show, the title, the number, the date and the publisher.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="4" y="3" width="72" height="8" fill="#141414"/><rect x="2" y="14" width="76" height="44" fill="#2747b3" stroke="#141414" stroke-width="1"/><circle cx="24" cy="37" r="18" fill="#fff" stroke="#c3312d" stroke-width="1.500"/><circle cx="24" cy="37" r="12" fill="none" stroke="#141414" stroke-width="5" stroke-dasharray="17 8.130"/><circle cx="24" cy="37" r="5" fill="#fff" stroke="#141414" stroke-width="1.500"/><circle cx="24" cy="37" r="1.500" fill="#141414"/><rect x="38" y="19" width="36" height="36" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="48" y="22" width="16" height="16" fill="#2c7a41" stroke="#141414" stroke-width="0.600"/><rect x="42" y="41" width="28" height="11" fill="#fff" stroke="#141414" stroke-width="0.600"/><path d="M44 44.500 H68 M44 48 H68" stroke="#2747b3" stroke-width="0.800"/></svg>`,
  },
  {
    value: 'riso-print',
    name: 'Riso Print',
    desc: 'Spot inks on white. The cover keeps its shape in a frame that is a little out of register. The episode title is large, with the show, the number and the date.',
    art: RISO_ART,
  },
  {
    value: 'standard',
    name: 'Standard',
    desc: 'The cover in the centre on a dark blur, with the title below. The show is under the title.',
    art: STANDARD_ART,
  },
];

const VIDEO_LAYOUTS: { value: VideoLayout; name: string; desc: string; art: string }[] = [
  {
    value: 'tube',
    name: 'Tube',
    desc: 'A portable television with a picture of the film or the episode on its screen. The title is very large beside it, with the series and the episode in a yellow box.',
    art: TUBE_ART(4, 0),
  },
  {
    value: 'one-sheet',
    name: 'Lobby one-sheet',
    desc: 'The poster in a cinema lightbox with a row of bulbs, on a wall of one ink from the poster. The title, year, runtime and rating are beside it.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="38" width="42" height="44" fill="#fff"/><rect y="44" width="80" height="16" fill="#c3312d"/><polygon points="5,9 31,7 35,9 9,11" fill="#444"/><polygon points="5,9 9,11 9,49 5,47" fill="#141414"/><polygon points="9,11 35,9 35,46 9,49" fill="#141414"/><polygon points="12,14 32,12.5 32,43 12,45.5" fill="#2c7a41" stroke="#fff" stroke-width="1"/><g fill="#e6c02a"><circle cx="10.5" cy="12.5" r="1"/><circle cx="16" cy="12" r="1"/><circle cx="22" cy="11.5" r="1"/><circle cx="28" cy="11" r="1"/><circle cx="33.5" cy="10.7" r="1"/><circle cx="10.5" cy="47.3" r="1"/><circle cx="16" cy="46.8" r="1"/><circle cx="22" cy="46.2" r="1"/><circle cx="28" cy="45.6" r="1"/><circle cx="33.5" cy="45" r="1"/></g><rect x="43" y="10" width="30" height="9" fill="#141414"/><rect x="43" y="22" width="24" height="9" fill="#141414"/><rect x="43" y="35" width="16" height="4" fill="#141414"/><rect x="62" y="34.5" width="7" height="5" fill="none" stroke="#141414" stroke-width="0.8"/></svg>`,
  },
  {
    value: 'rental',
    name: 'Rental tape',
    desc: 'A rental tape and its sleeve as solid objects. The poster is the front of the sleeve. The tape lies in front of it, with the episode or the film on its label.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><polygon points="7,11 29,3 34,6 12,14" fill="#141414"/><polygon points="7,11 12,14 12,54 7,51" fill="#fff"/><polygon points="12,14 34,6 34,40 12,54" fill="#fff"/><polygon points="14,16 32,9 32,39 14,51" fill="#2c7a41"/><circle cx="18" cy="44" r="3.2" fill="#fff"/><polygon points="27,41 60,21 77,31 77,38 45,57 27,47" fill="#141414"/><polygon points="43,41 56,33 63,37 50,45" fill="#fff"/><polygon points="52,50 76,36 76,39 52,53" fill="#fff"/><rect x="38" y="5" width="38" height="6" fill="#fff"/><rect x="38" y="14" width="30" height="3" fill="#fff"/></svg>`,
  },
  {
    value: 'riso-print',
    name: 'Riso Print',
    desc: 'Spot inks on white. The poster keeps its shape in a frame that is a little out of register. The film or the show is large, with the episode, the year and the runtime.',
    art: RISO_ART,
  },
  {
    value: 'standard',
    name: 'Standard',
    desc: 'The poster in the centre on a dark blur, with the title below. The episode, or the year and the runtime, is under the title.',
    art: STANDARD_ART,
  },
];

/**
 * A small panel (7.3" and smaller) draws the layouts of the other kinds in
 * a different arrangement too. Each has its own description, and its own
 * drawing where the arrangement is different.
 */
type SmallLayout = { desc: string; art?: string };
const SMALL_RISO_ART = (SMALL_LAYOUTS['riso-print'] as { art: string }).art;
const SMALL_AUDIOBOOK: Partial<Record<AudiobookLayout, SmallLayout>> = {
  listing: { desc: 'A radio-guide listing: the series and part, a large title, and who reads it. The writer shows too if the title leaves room.' },
  shelf: {
    desc: 'The book with its cover to the front, on a shelf with other books from your library. The title is across the top.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="5" y="5" width="52" height="8" fill="#fff"/><rect y="47" width="80" height="2.500" fill="#141414"/><rect x="5" y="23" width="8" height="24" fill="#e6c02a" stroke="#141414" stroke-width="0.800"/><rect x="13" y="19" width="8" height="28" fill="#c3312d" stroke="#141414" stroke-width="0.800"/><rect x="21" y="24" width="8" height="23" fill="#fff" stroke="#141414" stroke-width="0.800"/><rect x="29" y="21" width="8" height="26" fill="#2c7a41" stroke="#141414" stroke-width="0.800"/><rect x="37" y="23" width="8" height="24" fill="#141414"/><rect x="49" y="20" width="26" height="27" fill="#2c7a41" stroke="#fff" stroke-width="1.200"/><rect x="45" y="52" width="16" height="4.500" fill="#e6c02a" stroke="#141414" stroke-width="0.600"/><rect x="63" y="52" width="12" height="4.500" fill="#141414"/></svg>`,
  },
  library: {
    desc: 'A library book: the cover with a due date stamp below it, and the card with the title and the credits.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#e6c02a"/><rect x="5" y="5" width="28" height="28" fill="#2747b3" stroke="#fff" stroke-width="1"/><rect x="5" y="39" width="28" height="16" fill="#fff" stroke="#c3312d" stroke-width="1.200"/><rect x="9" y="43" width="12" height="2" fill="#c3312d"/><rect x="9" y="48" width="20" height="4" fill="#c3312d"/><rect x="38" y="5" width="16" height="4.500" fill="#fff" stroke="#141414" stroke-width="0.600"/><rect x="56" y="5" width="14" height="4.500" fill="#141414"/><rect x="38" y="14" width="37" height="41" fill="#fff" stroke="#141414" stroke-width="1"/><rect x="38" y="14" width="37" height="3" fill="#c3312d"/><rect x="42" y="22" width="26" height="6" fill="#141414"/><rect x="42" y="31" width="18" height="6" fill="#141414"/><rect x="42" y="42" width="24" height="2" fill="#141414"/><rect x="42" y="47" width="20" height="2" fill="#141414"/></svg>`,
  },
  paperback: {
    desc: 'A paperback with the author on its cover and the number of the book on a red disc. The title and the credits are beside it.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="5" y="5" width="30" height="50" fill="#141414"/><rect x="5" y="5" width="30" height="38" fill="#2c7a41" stroke="#141414" stroke-width="1"/><rect x="8" y="47" width="18" height="3" fill="#fff"/><circle cx="31" cy="38" r="5.500" fill="#c3312d" stroke="#fff" stroke-width="0.800"/><rect x="41" y="5" width="16" height="4.500" fill="#e6c02a" stroke="#141414" stroke-width="0.600"/><rect x="59" y="5" width="14" height="4.500" fill="#141414"/><rect x="41" y="14" width="30" height="6" fill="#141414"/><rect x="41" y="23" width="20" height="6" fill="#141414"/><rect x="41" y="36" width="34" height="1" fill="#141414"/><rect x="41" y="40" width="18" height="3" fill="#141414"/><rect x="41" y="47" width="34" height="1" fill="#141414"/><rect x="41" y="51" width="20" height="3" fill="#141414"/></svg>`,
  },
  'open-book': {
    desc: 'An open book with a ribbon. The cover is on the left page, and the series, the title and the credits are on the right page. An upright frame shows one page, with the cover above the title.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2c7a41"/><rect x="5" y="5" width="70" height="40" rx="1" fill="#fff" stroke="#141414" stroke-width="1.200"/><rect x="10" y="9" width="27" height="32" fill="#2747b3"/><path d="M40 5 H43.500 V49 L41.750 47 L40 49 Z" fill="#c3312d"/><rect x="50" y="10" width="18" height="1.800" fill="#141414"/><rect x="48" y="16" width="22" height="5.500" fill="#141414"/><rect x="51" y="24" width="16" height="5.500" fill="#141414"/><rect x="50" y="34" width="18" height="2" fill="#141414"/><rect x="42" y="51" width="16" height="4.500" fill="#fff" stroke="#141414" stroke-width="0.600"/><rect x="60" y="51" width="15" height="4.500" fill="#141414"/></svg>`,
  },
  'riso-print': { desc: 'Spot inks on white. The cover frame is a little out of register, and the title changes ink at each line. The author is below the title.', art: SMALL_RISO_ART },
  standard: { desc: 'The cover on a dark blur of the cover. The title and the author are below it, or beside it on a wide frame.' },
};
const SMALL_PODCAST: Partial<Record<PodcastLayout, SmallLayout>> = {
  listing: { desc: 'The same listing as for audiobooks: the show and the episode number, a large title, and the publisher. The date shows too if the title leaves room.' },
  'on-air': {
    desc: 'The show art above a studio sign. The sign shows ON AIR when the episode plays, and PAUSED when it does not.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="5" y="5" width="32" height="32" fill="#2c7a41" stroke="#fff" stroke-width="1"/><rect x="5" y="42" width="32" height="13" rx="1.500" fill="#141414" stroke="#fff" stroke-width="0.800"/><rect x="8" y="45" width="26" height="7" fill="#e6c02a" stroke="#c3312d" stroke-width="1"/><rect x="14" y="47" width="14" height="3" fill="#c3312d"/><rect x="42" y="14" width="30" height="7" fill="#fff"/><rect x="42" y="24" width="24" height="7" fill="#fff"/><rect x="42" y="35" width="16" height="3" fill="#fff"/><rect x="42" y="42" width="28" height="2" fill="#fff"/><rect x="42" y="48" width="14" height="2" fill="#fff"/></svg>`,
  },
  'archive-tape': {
    desc: 'An open-reel tape behind the card of its box. The title is across the top. The card has the show, the number and the date.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#fff"/><rect x="5" y="4" width="56" height="8" fill="#141414"/><rect y="16" width="80" height="44" fill="#c3312d"/><circle cx="22" cy="38" r="18" fill="#fff" stroke="#141414" stroke-width="1"/><circle cx="12" cy="36" r="4.500" fill="#c3312d"/><circle cx="14" cy="49" r="4.500" fill="#c3312d"/><rect x="24" y="21" width="51" height="34" fill="#e6c02a" stroke="#141414" stroke-width="1"/><rect x="27" y="24" width="24" height="24" fill="#2c7a41"/><rect x="55" y="24" width="17" height="4.500" fill="#141414"/><rect x="55" y="32" width="14" height="2" fill="#c3312d"/><rect x="55" y="36" width="12" height="2" fill="#141414"/><rect x="55" y="41" width="10" height="2" fill="#c3312d"/><rect x="55" y="48" width="13" height="4.500" fill="#2c7a41" stroke="#141414" stroke-width="0.600"/></svg>`,
  },
  'riso-print': { desc: 'Spot inks on white. The cover frame is a little out of register, and the episode title changes ink at each line. The show is below the title.', art: SMALL_RISO_ART },
  standard: { desc: 'The cover on a dark blur of the cover. The title and the show are below it, or beside it on a wide frame.' },
};
const SMALL_VIDEO: Partial<Record<VideoLayout, SmallLayout>> = {
  tube: {
    desc: 'A portable television with a picture of the film or the episode on its screen. The title is in tall capitals. A TV episode has its series and its episode number in a yellow box.',
    art: TUBE_ART(50, -4),
  },
  'one-sheet': {
    desc: 'The poster in a frame of cinema lamps, on one ink from the poster. The lamps are lit when the film plays. The title, year, runtime and rating are beside it.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#c3312d"/><rect x="5" y="5" width="28" height="50" fill="#141414"/><rect x="9" y="9" width="20" height="32" fill="#2747b3"/><circle cx="19" cy="20" r="5" fill="#e6c02a"/><g fill="#e6c02a"><circle cx="7" cy="7" r="0.900"/><circle cx="12" cy="7" r="0.900"/><circle cx="17" cy="7" r="0.900"/><circle cx="22" cy="7" r="0.900"/><circle cx="27" cy="7" r="0.900"/><circle cx="31" cy="7" r="0.900"/><circle cx="7" cy="43" r="0.900"/><circle cx="12" cy="43" r="0.900"/><circle cx="17" cy="43" r="0.900"/><circle cx="22" cy="43" r="0.900"/><circle cx="27" cy="43" r="0.900"/><circle cx="31" cy="43" r="0.900"/><circle cx="7" cy="13" r="0.900"/><circle cx="7" cy="19" r="0.900"/><circle cx="7" cy="25" r="0.900"/><circle cx="7" cy="31" r="0.900"/><circle cx="7" cy="37" r="0.900"/><circle cx="31" cy="13" r="0.900"/><circle cx="31" cy="19" r="0.900"/><circle cx="31" cy="25" r="0.900"/><circle cx="31" cy="31" r="0.900"/><circle cx="31" cy="37" r="0.900"/></g><rect x="9" y="47" width="20" height="3" fill="#fff"/><rect x="61" y="5" width="14" height="5" fill="#141414"/><rect x="38" y="19" width="34" height="8" fill="#fff"/><rect x="38" y="30" width="26" height="8" fill="#fff"/><rect x="38" y="42" width="18" height="3" fill="#fff"/><rect x="38" y="48" width="24" height="2" fill="#fff"/></svg>`,
  },
  rental: {
    desc: 'The poster as the sleeve of a rental tape, with a shop sticker. The tape is below the title, and its label shows play or pause.',
    art: `<svg viewBox="0 0 80 60"><rect width="80" height="60" fill="#2747b3"/><rect x="5" y="5" width="30" height="50" fill="#c3312d" stroke="#fff" stroke-width="1.500"/><circle cx="20" cy="24" r="8" fill="#e6c02a"/><rect x="5" y="9" width="13" height="5" fill="#e6c02a" stroke="#141414" stroke-width="0.600"/><rect x="40" y="5" width="34" height="8" fill="#fff"/><rect x="40" y="16" width="22" height="8" fill="#fff"/><rect x="40" y="28" width="20" height="2.500" fill="#fff"/><rect x="40" y="35" width="35" height="20" rx="1.500" fill="#141414" stroke="#fff" stroke-width="0.800"/><rect x="43" y="38" width="29" height="8" rx="1" fill="none" stroke="#fff" stroke-width="1"/><circle cx="51" cy="42" r="2.500" fill="#fff"/><circle cx="64" cy="42" r="2.500" fill="#fff"/><rect x="56.500" y="38" width="2" height="8" fill="#fff"/><rect x="43" y="48.500" width="29" height="4" fill="#fff"/></svg>`,
  },
  'riso-print': { desc: 'Spot inks on white. The poster frame is a little out of register, and the title changes ink at each line. The episode or the year is below the title.', art: SMALL_RISO_ART },
  standard: { desc: 'The poster on a dark blur of the poster. The title is below it, or beside it on a wide frame.' },
};

/** The layouts of `all` that the panel has, with the descriptions and the drawings for a small panel. */
function forPanel<T extends string, O extends { value: T; desc: string; art: string }>(all: O[], has: T[] | undefined, small: Partial<Record<T, SmallLayout>> | null): O[] {
  return all.filter(l => !has || has.includes(l.value)).map(l => (small && small[l.value] ? { ...l, ...small[l.value] } : l));
}

function layoutChoice<T extends string>(name: string, label: string, opts: { value: T; name: string; desc: string; art: string }[], current: T, onChange: (v: T) => void): HTMLElement {
  return h(
    'div',
    { class: 'layouts', role: 'radiogroup', 'aria-label': label },
    opts.map(l =>
      h(
        'label',
        { class: 'layout-opt' },
        h('input', { type: 'radio', name, value: l.value, checked: current === l.value, onchange: () => onChange(l.value) }),
        svg(l.art),
        h('span', { class: 'name' }, l.name, svg(icons.check, 'check')),
        h('span', { class: 'desc' }, l.desc),
      ),
    ),
  );
}

function group(title: string, help: Child): { el: HTMLElement; body: HTMLElement; saved: () => void } {
  const heading = h('h2', null, title);
  const body = h('div', { class: 'group-body' });
  const el = h('fieldset', { class: 'setting-group' }, h('div', { class: 'group-head' }, h('legend', { class: 'sr-only' }, title), heading, help ? h('p', null, help) : null), body);
  let timer = 0;
  return {
    el,
    body,
    saved: () => {
      heading.querySelector('.saved')?.remove();
      heading.append(h('span', { class: 'saved', role: 'status' }, svg(icons.check), 'Saved'));
      window.clearTimeout(timer);
      timer = window.setTimeout(() => heading.querySelector('.saved')?.remove(), 2200);
    },
  };
}

/** Release notes are Markdown from the changelog. Show headings, lists and
 * paragraphs as text: no HTML from the notes reaches the page. */
function notesText(md: string): HTMLElement {
  const out = h('div', { class: 'release-notes', tabindex: 0, role: 'region', 'aria-label': 'Release notes' });
  let list: HTMLElement | null = null;
  for (const raw of md.split('\n')) {
    const line = raw.trimEnd();
    // The developer details stay on the release page.
    if (/^#+ For developers\s*$/i.test(line)) break;
    const item = /^\s*[-*] (.*)$/.exec(line);
    if (item) {
      if (!list) out.append((list = h('ul')));
      list.append(h('li', null, item[1]!.replace(/[*`]/g, '')));
      continue;
    }
    if (/^\s+\S/.test(line) && list?.lastElementChild) {
      list.lastElementChild.append(' ', line.trim().replace(/[*`]/g, ''));
      continue;
    }
    list = null;
    const head = /^#+ (.*)$/.exec(line);
    if (head) out.append(h('p', { class: 'notes-head' }, head[1]!));
    else if (line.trim()) out.append(h('p', null, line.replace(/[*`]/g, '')));
  }
  return out;
}

const HANDBOOK_UPDATE = 'https://odd-orbit-software.github.io/Gatefold/usage/settings/#updates';

function updatesGroup(): { el: HTMLElement; render: (u: UpdateView) => void; tick: (u: UpdateView) => void } {
  const g = group('Updates', 'Gatefold checks for a new release once a day. It installs one only when you tap Install.');
  g.el.id = 'updates';
  g.el.querySelector('h2')?.setAttribute('tabindex', '-1');
  let installing = false;
  let notesOpen = false;
  let lastCheck: HTMLElement | null = null;
  const checkText = (u: UpdateView): string => (u.checked_at ? `${u.error ? 'Last try' : 'Last check'} ${agoText(u.checked_at)}` : '');
  const tick = (u: UpdateView): void => {
    if (lastCheck) lastCheck.textContent = checkText(u);
  };
  const render = (u: UpdateView): void => {
    const rows: HTMLElement[] = [];
    const line = (kind: 'ok' | 'busy' | 'error' | 'off' | '', text: Child) => h('p', { class: 'status-line', role: 'status' }, mark(kind), text);
    const v = u.available?.version;
    if (u.busy === 'checking') rows.push(line('busy', 'Checking for a new release'));
    else if (u.busy === 'downloading') rows.push(line('busy', `Downloading and checking ${v ?? 'the release'}`));
    else if (u.busy === 'restarting') {
      rows.push(line('busy', `Installing ${v ?? 'the release'}. The frame restarts.`));
      rows.push(h('p', { class: 'help' }, 'This takes about 2 minutes. The picture stays on the frame. This page continues when the frame is back.'));
    } else if (u.available) rows.push(line('', `Gatefold ${u.available.version} is available`));
    else if (u.checked_at && !u.error) rows.push(line('ok', `Gatefold ${u.current} is up to date`));
    else rows.push(line('', `Gatefold ${u.current}`));

    const o = u.outcome;
    if (o && !u.busy) {
      if (o.phase === 'installed' && o.to === u.current) rows.push(h('p', { class: 'help' }, `Updated from ${o.from} to ${o.to} ${agoText(o.at)}.`));
      else if (o.phase === 'rolled_back') rows.push(h('div', { class: 'notice error', role: 'alert' }, mark('error'), h('p', null, `Version ${o.to} did not start, so Gatefold put back ${o.from}. ${o.message ?? ''}`)));
      else if (o.phase === 'failed') rows.push(h('div', { class: 'notice error', role: 'alert' }, mark('error'), h('p', null, `The last update did not install. ${o.message ?? ''}`)));
    }
    if (u.error && !u.busy) rows.push(h('div', { class: 'notice error', role: 'alert' }, mark('error'), h('p', null, u.error)));

    if (u.available && u.busy !== 'restarting') {
      const r = u.available;
      const published = r.published ? new Date(r.published).toLocaleDateString(undefined, { day: 'numeric', month: 'long', year: 'numeric' }) : '';
      const details = h(
        'details',
        { class: 'notes', open: notesOpen },
        h('summary', null, h('span', null, `What is new in ${r.version}`, published ? h('span', { class: 'mute' }, ` · ${published}`) : null), svg(icons.down)),
        notesText(r.notes),
        h('p', null, h('a', { class: 'ext', href: r.url, target: '_blank', rel: 'noopener noreferrer' }, 'Release page', svg(icons.open), h('span', { class: 'sr-only' }, ' (opens in a new tab)'))),
      );
      details.addEventListener('toggle', () => (notesOpen = details.open));
      rows.push(details);
      if (u.supported) {
        const install = button(`Install ${r.version}`, { disabled: !!u.busy || installing });
        install.onclick = async () => {
          installing = true;
          install.disabled = true;
          try {
            await api('POST', '/update/install', { version: r.version });
          } catch (e) {
            toast(e instanceof Error ? e.message : String(e), 'error');
          } finally {
            installing = false;
          }
        };
        rows.push(h('div', { class: 'actions' }, install));
        rows.push(h('p', { class: 'help' }, 'Gatefold checks the signature of the release, restarts with the new version, and puts back this version if the new one does not start.'));
      } else {
        rows.push(
          h('p', { class: 'help' }, 'This frame cannot install updates from here. Install the release by hand: ', h('a', { class: 'ext', href: HANDBOOK_UPDATE, target: '_blank', rel: 'noopener noreferrer' }, 'read the handbook', svg(icons.open), h('span', { class: 'sr-only' }, ' (opens in a new tab)')), '.'),
        );
      }
    }
    lastCheck = null;
    if (!u.busy) {
      const check = button('Check now', { class: 'btn secondary' });
      check.onclick = async () => {
        check.disabled = true;
        try {
          await api('POST', '/update/check');
        } catch (e) {
          toast(e instanceof Error ? e.message : String(e), 'error');
        }
      };
      lastCheck = h('span', { class: 'help small mute' }, checkText(u));
      rows.push(h('div', { class: 'actions' }, check, lastCheck));
    }
    g.body.replaceChildren(...rows);
  };
  return { el: g.el, render, tick };
}

function field(label: string, control: Child, help?: Child): HTMLElement {
  return h('div', { class: 'field' }, h('span', { class: 'label' }, label), control, help ? h('p', { class: 'help' }, help) : null);
}

function speedSwitch(name: string, legend: string, value: Speed, onChange: (s: Speed) => void): HTMLElement {
  const times = data.state?.panel.refresh_times ?? [];
  return segmented(
    name,
    legend,
    panelSpeeds().map(s => {
      const t = times.find(x => x.speed === s.speed);
      const rpm = s.rpm === '33⅓' ? ['33', h('small', null, '⅓')] : s.rpm;
      return {
        value: s.speed,
        label: [h('span', { class: 'rpm' }, rpm), h('span', { class: 'what' }, s.what), t ? h('span', { class: 'time' }, `about ${Math.round(t.cold)} s`) : null],
        title: `${s.rpm}: ${s.what}`,
      };
    }),
    value,
    onChange,
    'speed',
  );
}

interface ApiToken {
  id: string;
  name: string;
  created: number;
  last_used: number | null;
}

/** API tokens for scripts: make, list and revoke. The secret shows once. */
function tokenGroup(): HTMLElement {
  const g = group('API tokens', 'A script can use the JSON API with a token. A token cannot change the password or the tokens.');
  const fresh = h('div', { class: 'token-fresh-slot' });
  /** The id of the token in the one-time box. */
  let freshId = '';
  const clearFresh = () => {
    freshId = '';
    replace(fresh);
  };
  const list = h('ul', { class: 'token-list', 'aria-label': 'API tokens' });
  const name = h('input', { id: 'token-name', type: 'text', maxLength: 60, required: true, autocomplete: 'off', placeholder: 'For example, Home Assistant' });
  const submit = h('button', { type: 'submit', class: 'btn' }, 'Make a token');
  const form = h(
    'form',
    {
      class: 'stack',
      onsubmit: (e: Event) => {
        e.preventDefault();
        void busy(submit, 'Making', async () => {
          const r = await api<{ token: ApiToken; secret: string }>('POST', '/tokens', { name: name.value });
          form.reset();
          const done = button('Done', { class: 'btn secondary' });
          done.onclick = () => {
            clearFresh();
            name.focus();
          };
          freshId = r.token.id;
          replace(
            fresh,
            h(
              'div',
              { class: 'token-fresh' },
              h('p', null, h('strong', null, `Copy the token for ${r.token.name} now.`), ' Gatefold does not show it again.'),
              copyRow('Token', r.secret),
              h('div', { class: 'actions' }, done),
            ),
          );
          g.saved();
          await load();
          fresh.querySelector<HTMLButtonElement>('.copy-row button')?.focus();
        });
      },
    },
    h('div', { class: 'field' }, h('label', { for: 'token-name' }, 'Name of the new token'), name),
    h('div', { class: 'actions' }, submit),
  );

  async function load(): Promise<void> {
    try {
      const all = await api<ApiToken[]>('GET', '/tokens');
      replace(list, ...(all.length ? all.map(row) : [h('li', { class: 'mute' }, 'No tokens.')]));
    } catch (e) {
      replace(list, h('li', { class: 'mute' }, e instanceof Error ? e.message : String(e)));
    }
  }

  function row(t: ApiToken): HTMLElement {
    let armed = false;
    const revoke = button('Revoke', { class: 'btn secondary danger-outline', 'aria-label': `Revoke ${t.name}` }, icons.trash);
    revoke.onclick = () => {
      if (!armed) {
        armed = true;
        replace(revoke, svg(icons.trash), 'Revoke it. Scripts with this token stop working');
        revoke.setAttribute('aria-label', `Revoke ${t.name} now. Scripts with this token stop working`);
        revoke.classList.add('danger');
        return;
      }
      const index = Array.from(list.children).indexOf(revoke.closest('li')!);
      void busy(revoke, 'Revoking', async () => {
        await api('DELETE', `/tokens/${t.id}`);
        if (t.id === freshId) clearFresh();
        toast(`${t.name} is revoked`);
        await load();
        const buttons = list.querySelectorAll<HTMLButtonElement>('.token button');
        (buttons[Math.min(index, buttons.length - 1)] ?? name).focus();
      });
    };
    // The frame writes the last use at most once a day.
    const used = !t.last_used ? 'Not used' : Date.now() / 1000 - t.last_used < 86400 ? 'Used in the last day' : `Last used ${agoText(t.last_used)}`;
    return h('li', { class: 'token' }, h('div', null, h('strong', null, t.name), h('p', { class: 'small mute' }, `Made ${agoText(t.created)} · ${used}`)), revoke);
  }

  g.body.append(fresh, list, form);
  void load();
  return g.el;
}

/** The actions in the button menus, in menu order. */
const BUTTON_ACTIONS: { value: ButtonAction; name: string }[] = [
  { value: 'none', name: 'No action' },
  { value: 'play_pause', name: 'Play or pause' },
  { value: 'next', name: 'Next photo or track' },
  { value: 'previous', name: 'Previous photo or track' },
  { value: 'show_photos', name: 'Show photos for 30 minutes' },
  { value: 'next_layout', name: 'Next now-playing layout' },
  { value: 'refresh', name: 'Refresh the screen' },
  { value: 'orientation', name: 'Change the orientation' },
  { value: 'show_address', name: 'Show the web address and QR code' },
  { value: 'quiet_start', name: 'Start quiet hours now' },
  { value: 'quiet_stop', name: 'Stop quiet hours now' },
];

/** The names of the player commands, as the status line shows them. */
const PLAYER_NAMES: Partial<Record<ButtonAction, string>> = {
  play_pause: 'Play or pause',
  next: 'Next track',
  previous: 'Previous track',
};

/** Why an action did not work. The server refuses these for one reason each. */
const WHY_NOT: Partial<Record<ButtonAction, string>> = {
  next_layout: 'Next now-playing layout works only when something plays, and only when the frame has more than one layout for it.',
  show_address: 'The frame has no network address now. Check its Wi-Fi.',
};

/** How long the letter of a pushed button stays black, in seconds. */
const PUSH_LIT = 5;

/** A switch with a title and help text, as the other settings switches. */
function switchRow(title: string, help: string, checked: boolean, onchange: (v: boolean) => void): HTMLElement {
  const input = h('input', { type: 'checkbox', checked, onchange: () => onchange(input.checked) });
  return h('label', { class: 'switch' }, h('span', null, h('strong', null, title), h('br'), h('span', { class: 'mute small' }, help)), input);
}

export function buttonActionName(a: ButtonAction): string {
  return BUTTON_ACTIONS.find(x => x.value === a)?.name ?? a;
}

let zoneList: Promise<{ system: string; zones: string[] }> | null = null;
/** The time zones of the frame, fetched once. */
function timeZones(): Promise<{ system: string; zones: string[] }> {
  zoneList ??= api<{ system: string; zones: string[] }>('GET', '/time-zones').catch(e => {
    zoneList = null;
    throw e;
  });
  return zoneList;
}

export function settingsScreen(section?: string): Screen {
  const live = h('div', { class: 'settings' });
  const fixed = h('div', { class: 'settings' });
  const el = h('main', null, h('div', { class: 'screen-head' }, h('div', null, h('h1', null, 'Settings'), h('p', { class: 'sub' }, 'Gatefold saves each change at once'))), live, fixed);

  async function save(p: Patch, g: { saved: () => void }, after?: string): Promise<void> {
    try {
      const s = await api<Settings>('PATCH', '/settings', p);
      setSettings(s);
      g.saved();
      if (after) toast(after);
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
      lastKey = '';
      update();
    }
  }

  function reprocessNote(): string {
    const n = data.photos?.length ?? 0;
    if (!n) return '';
    const min = Math.max(1, Math.round((n * 12) / 60));
    return `Gatefold prepares all ${plural(n, 'photo')} again. This takes about ${plural(min, 'minute')}.`;
  }

  function renderLive(s: Settings): void {
    // Frame
    // A small panel has its own arrangement of each layout.
    const small = data.state?.panel.small ?? false;
    const has = data.state?.panel.music_layouts;
    const layouts = LAYOUTS.filter(l => !has || has.includes(l.value)).map(l => (small ? { ...l, ...SMALL_LAYOUTS[l.value] } : l));
    // The panel shows Standard for a layout that it does not have.
    const shownLayout: Layout = layouts.some(l => l.value === s.layout) ? s.layout : 'standard';
    const frame = group('Frame', 'How the frame hangs on the wall.');
    frame.body.append(
      field(
        'Orientation',
        segmented<Orientation>(
          'orientation',
          'Orientation',
          [
            { value: 'landscape', label: [svg(icons.landscape), 'Landscape'] },
            { value: 'portrait', label: [svg(icons.portrait), 'Portrait'] },
          ],
          s.orientation,
          v => void save({ orientation: v }, frame, 'The frame shows the next photo in the new orientation.'),
        ),
        'Gatefold prepares each photo for both orientations, so a change shows at once.',
      ),
    );

    // Slideshow
    const show = group('Slideshow', 'When nothing plays, the frame shows your photos.');
    const interval = h(
      'select',
      { id: 'interval', onchange: () => void save({ slideshow: { interval_minutes: Number(interval.value) } }, show) },
      INTERVALS.map(m => h('option', { value: String(m), selected: m === s.slideshow.interval_minutes }, intervalText(m))),
    );
    if (!INTERVALS.includes(s.slideshow.interval_minutes)) {
      interval.prepend(h('option', { value: String(s.slideshow.interval_minutes), selected: true }, intervalText(s.slideshow.interval_minutes)));
    }
    const fitChoices = h(
      'div',
      { class: 'choices', role: 'radiogroup', 'aria-label': 'Fit' },
      (
        [
          ['fill', 'Fill the frame', 'Crop each photo to the frame. Set the part to keep on each photo’s page.'],
          ['fit', 'Show the whole photo', 'Add borders where the photo does not fill the frame.'],
        ] as const
      ).map(([v, t, d]) =>
        h(
          'label',
          { class: 'choice' },
          h('input', { type: 'radio', name: 'fit', value: v, checked: s.slideshow.fit === v, onchange: () => void save({ slideshow: { fit: v } }, show, reprocessNote() || undefined) }),
          h('span', { class: 't' }, t),
          h('span', { class: 'd' }, d),
        ),
      ),
    );
    const borders: [string, [number, number, number]][] = [
      ['White', [255, 255, 255]],
      ['Black', [0, 0, 0]],
    ];
    const border = h(
      'div',
      { class: 'swatches', role: 'radiogroup', 'aria-label': 'Border colour' },
      borders.map(([name, rgb]) => {
        const swatch = h('i');
        swatch.style.background = `rgb(${rgb.join(' ')})`;
        return h(
          'label',
          { class: 'swatch' },
          h('input', { type: 'radio', name: 'border', value: name, checked: rgb.join() === s.slideshow.border.join(), onchange: () => void save({ slideshow: { border: rgb } }, show, reprocessNote() || undefined) }),
          swatch,
          name,
        );
      }),
    );
    show.body.append(
      h('div', { class: 'field' }, h('label', { for: 'interval' }, 'Change the photo every'), interval),
      field(
        'Order',
        segmented<'shuffle' | 'upload'>(
          'order',
          'Order',
          [
            { value: 'shuffle', label: 'Shuffle' },
            { value: 'upload', label: 'Upload order' },
          ],
          s.slideshow.order,
          v => void save({ slideshow: { order: v } }, show),
        ),
        'Shuffle shows every photo once before it shows a photo again.',
      ),
      field('Fit', fitChoices),
    );
    if (s.slideshow.fit === 'fit') show.body.append(field('Border colour', border));

    // Quiet hours
    const quiet = group('Quiet hours', 'The slideshow stops during the hours that you set. The picture stays on the frame.');
    const q = s.quiet;
    const qOn = h('input', { type: 'checkbox', checked: q.enabled, onchange: () => void save({ quiet: { enabled: qOn.checked } }, quiet) });
    quiet.body.append(h('label', { class: 'switch' }, h('span', null, h('strong', null, 'Use quiet hours')), qOn));
    if (q.enabled) {
      const time = (id: string, value: string, key: 'start' | 'end') => {
        const el = h('input', { id, type: 'time', value, required: true, step: 60, 'aria-describedby': 'quiet-help' });
        el.addEventListener('change', () => {
          if (el.value) void save({ quiet: { [key]: el.value } }, quiet);
        });
        return el;
      };
      const zones = h('select', { id: 'quiet-zone', onchange: () => void save({ quiet: { time_zone: zones.value } }, quiet) }, h('option', { value: '', selected: !q.time_zone }, 'The time zone of the frame'));
      if (q.time_zone) zones.append(h('option', { value: q.time_zone, selected: true }, q.time_zone));
      void timeZones().then(tz => {
        zones.firstElementChild!.textContent = `The time zone of the frame (${tz.system})`;
        for (const z of tz.zones) if (z !== q.time_zone) zones.append(h('option', { value: z }, z));
      });
      const qPlay = h('input', { type: 'checkbox', checked: q.now_playing, onchange: () => void save({ quiet: { now_playing: qPlay.checked } }, quiet) });
      quiet.body.append(
        h(
          'div',
          { class: 'field' },
          h(
            'div',
            { class: 'field-pair' },
            h('div', { class: 'field' }, h('label', { for: 'quiet-start' }, 'From'), time('quiet-start', q.start, 'start')),
            h('div', { class: 'field' }, h('label', { for: 'quiet-end' }, 'To'), time('quiet-end', q.end, 'end')),
          ),
          h('p', { class: 'help', id: 'quiet-help' }, 'If the end time is before the start time, quiet hours end on the next day.'),
        ),
        h('div', { class: 'field' }, h('label', { for: 'quiet-zone' }, 'Time zone'), zones),
        h(
          'label',
          { class: 'switch' },
          h('span', null, h('strong', null, 'Also stop now playing'), h('br'), h('span', { class: 'mute small' }, 'When this is on, music, audiobooks, podcasts, films and TV do not show on the frame during quiet hours.')),
          qPlay,
        ),
      );
    }

    // Buttons
    const buttons = group('Buttons', 'Each button on the side of the frame can do one action. After you push a button, its letter here is black for a few seconds. While something plays, Next and Previous change the track, not the photo. The player actions work only with Spotify Premium and Jellyfin.');
    const last = data.state?.last_button;
    for (const letter of ['a', 'b', 'c', 'd'] as ButtonLetter[]) {
      const id = `button-${letter}`;
      const sel = h(
        'select',
        { id, onchange: () => void save({ buttons: { [letter]: sel.value as ButtonAction } }, buttons) },
        BUTTON_ACTIONS.map(a => h('option', { value: a.value, selected: s.buttons[letter] === a.value }, a.name)),
      );
      const pushed = last && last.button.toLowerCase() === letter && Date.now() / 1000 - last.at < PUSH_LIT;
      buttons.body.append(
        h(
          'div',
          { class: `field button-row${pushed ? ' pushed' : ''}` },
          h('label', { for: id }, h('span', { class: 'button-key', 'aria-hidden': 'true' }, letter.toUpperCase()), `Button ${letter.toUpperCase()}`),
          sel,
        ),
      );
    }
    if (last && Date.now() / 1000 - last.at < 600) {
      const what = buttonActionName(last.action);
      // A player command has a note: the service, or why it failed.
      const player = last.note !== null && last.action !== 'show_address';
      const result = last.closed_address
        ? 'It closed the address screen.'
        : last.action === 'none'
          ? `Button ${last.button} has no action.`
          : last.pending
            ? `Sending “${PLAYER_NAMES[last.action] ?? what}” to ${last.note}…`
            : last.done && player
              ? `Action: ${PLAYER_NAMES[last.action] ?? what} on ${last.note}.`
              : last.done
                ? `Action: ${what.replace(' or track', '')}.`
                : player
                  ? (last.note ?? '')
                  : (WHY_NOT[last.action] ?? `Gatefold cannot do “${what}” now.`);
      buttons.body.append(
        // Announce the line only when it is new, not at each minute.
        h('p', { class: 'help small', role: Date.now() / 1000 - last.at < 60 ? 'status' : undefined }, `Last push: button ${last.button}, ${agoText(last.at)}. ${result}`),
      );
    }

    // Refresh speed
    const speed = group(
      'Refresh speed',
      'Slower refreshes give deeper colour. The panel is a little faster when it refreshed less than a minute before.',
    );
    speed.body.append(
      field('Photos', speedSwitch('speed-photos', 'Refresh speed for photos', s.refresh.photos, v => void save({ refresh: { photos: v } }, speed))),
      field('Music', speedSwitch('speed-now', 'Refresh speed for music', s.refresh.now_playing, v => void save({ refresh: { now_playing: v } }, speed))),
      field('Audiobooks and podcasts', speedSwitch('speed-spoken', 'Refresh speed for audiobooks and podcasts', s.refresh.spoken, v => void save({ refresh: { spoken: v } }, speed)), 'These play for a long time, so a slow refresh with deeper colour is the default.'),
      field('Films and TV', speedSwitch('speed-video', 'Refresh speed for films and TV', s.refresh.video, v => void save({ refresh: { video: v } }, speed))),
    );

    // Layout
    const layout = group('Now-playing layout', 'What the frame shows when music plays. Link a service in Services.');
    const picker = [
      h(
        'div',
        { class: 'layouts', role: 'radiogroup', 'aria-label': 'Now-playing layout' },
        layouts.map(l =>
          h(
            'label',
            { class: 'layout-opt' },
            h('input', { type: 'radio', name: 'layout', value: l.value, checked: shownLayout === l.value, onchange: () => void save({ layout: l.value }, layout) }),
            svg(l.art),
            h('span', { class: 'name' }, l.name, svg(icons.check, 'check')),
            h('span', { class: 'desc' }, l.desc),
          ),
        ),
      ),
    ];
    layout.body.append(...picker);
    const anticipate = h('input', {
      type: 'checkbox',
      checked: s.now_playing.anticipate,
      onchange: () => void save({ now_playing: { anticipate: anticipate.checked } }, layout),
    });
    layout.body.append(
      h(
        'label',
        { class: 'switch' },
        h(
          'span',
          null,
          h('strong', null, 'Change before the next track'),
          h('br'),
          h('span', { class: 'mute small' }, 'The refresh starts before the track ends, so the next track is on the frame when it starts. A skip or a new order causes one more refresh.'),
        ),
        anticipate,
      ),
      switchRow(
        'Album mode',
        'When you play an album in order, the frame shows the album, not each track, and does not refresh at each track. A shuffled playlist still shows each track. If the service does not send its queue, the album shows from the second track.',
        s.now_playing.album_mode,
        v => void save({ now_playing: { album_mode: v } }, layout),
      ),
    );

    // The layouts that the panel has for the other kinds. The panel shows
    // Standard for a layout that it does not have.
    const panel = data.state?.panel;
    const audiobookLayouts = forPanel(AUDIOBOOK_LAYOUTS, panel?.audiobook_layouts, small ? SMALL_AUDIOBOOK : null);
    const podcastLayouts = forPanel(PODCAST_LAYOUTS, panel?.podcast_layouts, small ? SMALL_PODCAST : null);
    const videoLayouts = forPanel(VIDEO_LAYOUTS, panel?.video_layouts, small ? SMALL_VIDEO : null);
    const shown = <T extends string>(opts: { value: T }[], v: T): T => (opts.some(l => l.value === v) ? v : ('standard' as T));

    // Spoken word
    const spoken = group('Audiobook and podcast layout', 'What the frame shows for audiobooks and podcast episodes.');
    spoken.body.append(
      field('Audiobooks', layoutChoice('layout-audiobook', 'Audiobook layout', audiobookLayouts, shown(audiobookLayouts, s.now_playing.audiobook), v => void save({ now_playing: { audiobook: v } }, spoken))),
      field('Podcasts', layoutChoice('layout-podcast', 'Podcast layout', podcastLayouts, shown(podcastLayouts, s.now_playing.podcast), v => void save({ now_playing: { podcast: v } }, spoken))),
    );

    const video = group('Film and TV layout', 'What the frame shows for films and for TV episodes. Each has its own layout.');
    video.body.append(
      field('Films', layoutChoice('layout-video', 'Film layout', videoLayouts, shown(videoLayouts, s.now_playing.video), v => void save({ now_playing: { video: v } }, video))),
      field('TV episodes', layoutChoice('layout-tv', 'TV layout', videoLayouts, shown(videoLayouts, s.now_playing.tv), v => void save({ now_playing: { tv: v } }, video))),
    );
    video.body.append(
      switchRow(
        'Series mode',
        'For a TV show, the frame shows the show and its series number, for example Series 2, not each episode. It changes only at a new series or a new show.',
        s.now_playing.series_mode,
        v => void save({ now_playing: { series_mode: v } }, video),
      ),
    );

    // Colour
    const colour = group('Photo colour', `The panel has ${inkCount()} inks. This method mixes them into the colours of your photos.`);
    colour.body.append(
      h(
        'div',
        { class: 'choices', role: 'radiogroup', 'aria-label': 'Colour method' },
        (['auto', 'pimoroni', 'gatefold'] as DitherMode[]).map(m =>
          h(
            'label',
            { class: 'choice' },
            h('input', { type: 'radio', name: 'dither', value: m, checked: s.dither === m, onchange: () => void save({ dither: m }, colour, reprocessNote() || undefined) }),
            h('span', { class: 't' }, DITHER[m].name, m === 'auto' ? ' (recommended)' : ''),
            h('span', { class: 'd' }, DITHER[m].what),
          ),
        ),
      ),
      h('p', { class: 'help small mute' }, 'You can also set the method for one photo, on its page.'),
    );

    // A panel with one speed has no speed to set.
    const groups = [frame, show, quiet, buttons, panelSpeeds().length > 1 ? speed : null, layout, spoken, video, colour];
    replace(live, ...groups.flatMap(g => (g ? [g.el] : [])));
  }

  function renderFixed(): void {
    const pw = group('Password', 'Everybody who uses this web UI needs the password.');
    const cur = h('input', { id: 'pw-cur', type: 'password', autocomplete: 'current-password', required: true });
    const next = h('input', { id: 'pw-new', type: 'password', autocomplete: 'new-password', minLength: 8, required: true });
    const again = h('input', { id: 'pw-again', type: 'password', autocomplete: 'new-password', required: true });
    const submit = h('button', { type: 'submit', class: 'btn' }, 'Change the password');
    const form = h(
      'form',
      {
        class: 'stack',
        onsubmit: (e: Event) => {
          e.preventDefault();
          if (next.value !== again.value) {
            again.setAttribute('aria-invalid', 'true');
            toast('The two new passwords are not the same.', 'error');
            return;
          }
          again.removeAttribute('aria-invalid');
          void busy(submit, 'Changing', async () => {
            await api('POST', '/auth/password', { current: cur.value, new: next.value });
            form.reset();
            pw.saved();
            toast('The password is changed. Other phones and computers must log in again.');
          });
        },
      },
      h('div', { class: 'field' }, h('label', { for: 'pw-cur' }, 'Current password'), cur),
      h('div', { class: 'field' }, h('label', { for: 'pw-new' }, 'New password'), next, h('p', { class: 'help' }, '8 or more characters.')),
      h('div', { class: 'field' }, h('label', { for: 'pw-again' }, 'New password again'), again),
      h('div', { class: 'actions' }, submit),
    );
    const logout = h('button', { type: 'button', class: 'link-btn' }, svg(icons.logout), 'Log out of this browser');
    logout.addEventListener('click', async () => {
      stopLive();
      await api('POST', '/auth/logout').catch(() => {});
      location.hash = '';
      location.reload();
    });
    pw.body.append(form, logout);

    const s = data.state;
    const about = group('About', null);
    const tokens = tokenGroup();
    about.body.append(
      h(
        'dl',
        { class: 'credits about' },
        h('dt', null, 'Version'),
        h('dd', null, s?.version ?? ''),
        h('dt', null, 'Panel'),
        h('dd', null, s ? `${s.panel.name}, ${s.panel.width}\u00a0×\u00a0${s.panel.height}` : ''),
        h('dt', null, 'Licence'),
        h('dd', null, 'PolyForm Noncommercial 1.0.0'),
        h('dt', null, 'Handbook'),
        h('dd', null, h('a', { class: 'ext', href: 'https://odd-orbit-software.github.io/Gatefold/', target: '_blank', rel: 'noopener noreferrer' }, 'Set up and use Gatefold', svg(icons.open), h('span', { class: 'sr-only' }, ' (opens in a new tab)'))),
        h('dt', null, 'Made by'),
        h('dd', null, h('a', { class: 'ext', href: 'https://oddorbit.software', target: '_blank', rel: 'noopener noreferrer' }, 'Odd Orbit Software', svg(icons.open), h('span', { class: 'sr-only' }, ' (opens in a new tab)'))),
      ),
    );
    replace(fixed, pw.el, tokens, updates.el, about.el);
    if (data.state) updates.render(data.state.update);
  }

  const updates = updatesGroup();
  let updateKey = '';

  let lastKey = '';
  let pushTimer = 0;
  function update(): void {
    const s = data.settings;
    if (!s || !data.state) return;
    // The update group: on each change, and each minute for the "ago" text.
    const u = data.state.update;
    const uKey = JSON.stringify(u);
    if (uKey !== updateKey) {
      updateKey = uKey;
      updates.render(u);
    } else updates.tick(u);
    const push = data.state.last_button;
    const age = push ? Date.now() / 1000 - push.at : 1e9;
    // The pushed letter goes off after PUSH_LIT seconds. The "ago" text
    // changes each minute for 10 minutes.
    window.clearTimeout(pushTimer);
    if (age < PUSH_LIT) pushTimer = window.setTimeout(update, (PUSH_LIT - age) * 1000 + 50);
    else if (age < 600) pushTimer = window.setTimeout(update, 60_000 - (age % 60) * 1000);
    const key = JSON.stringify([s, data.photos?.length ?? 0, data.state.panel.refresh_times, push, age < PUSH_LIT, age < 600 ? Math.floor(age / 60) : -1]);
    if (key === lastKey) return;
    // Keep keyboard focus on the control that the owner used.
    const focused = document.activeElement as HTMLInputElement | null;
    const focusName = focused && live.contains(focused) ? `${focused.name}|${focused.value}|${focused.id}` : null;
    lastKey = key;
    renderLive(s);
    if (focusName) {
      const [name, value, id] = focusName.split('|');
      const target = (id ? live.querySelector<HTMLElement>(`#${CSS.escape(id)}`) : null) ?? live.querySelector<HTMLElement>(`input[name="${CSS.escape(name!)}"][value="${CSS.escape(value!)}"]`);
      target?.focus();
    }
  }

  renderFixed();
  update();
  if (section === 'updates') {
    // From the Now screen: show the Updates group, not the top of the page.
    requestAnimationFrame(() => {
      updates.el.scrollIntoView({ block: 'start' });
      updates.el.querySelector<HTMLElement>('h2')?.focus({ preventScroll: true });
    });
  }
  return { el, update, title: 'Settings' };
}

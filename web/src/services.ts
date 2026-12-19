// Services: the accounts that can take over the frame, in priority order.
// Providers come in milestone 3. Until then this screen explains the crate.

import { h } from './dom';
import type { Screen } from './ui';

const COMING = [
  { name: 'Spotify', what: 'Music' },
  { name: 'Navidrome', what: 'Music, from your server' },
  { name: 'Jellyfin', what: 'Music, films and TV' },
  { name: 'Plex', what: 'Music, films and TV' },
];

export function servicesScreen(): Screen {
  const el = h(
    'main',
    null,
    h('div', { class: 'screen-head' }, h('div', null, h('h1', null, 'Services'), h('p', { class: 'sub' }, 'Nothing is linked yet'))),
    h(
      'div',
      { class: 'stack' },
      h(
        'p',
        null,
        'When a linked account plays, the frame shows the album art or the poster, then goes back to your photos. ',
        'If two accounts play at the same time, the record nearer the front of the crate wins.',
      ),
      h(
        'div',
        null,
        h('p', { class: 'crate-caption' }, h('span', null, 'The crate'), h('span', { class: 'mute' }, 'Coming in the next release')),
        h(
          'ol',
          { class: 'crate', 'aria-label': 'Services that come in the next release' },
          COMING.map((c, i) =>
            h(
              'li',
              { class: 'spine future' },
              h('span', { class: 'slot', 'aria-hidden': 'true' }, String(i + 1)),
              h('strong', null, c.name),
              h('span', { class: 'what' }, c.what),
            ),
          ),
        ),
      ),
      h('p', { class: 'mute small' }, 'You will log in to each service here, and drag the records to set the order. The frame never shows account names.'),
    ),
  );
  return { el, title: 'Services' };
}

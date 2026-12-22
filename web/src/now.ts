// Now: what is on the frame, the live state in words, and the next photo.

import { api, type State } from './api';
import { data, everySecond } from './data';
import { h, replace, svg } from './dom';
import { agoText, catNo, clockText, plural, secondsText, speedInfo, untilText } from './format';
import { disc, icons } from './icons';
import { busy, mark, toast, type Screen } from './ui';

type Phase = 'empty' | 'preparing' | 'refreshing' | 'error' | 'address' | 'playing' | 'showing';

function phase(s: State): Phase {
  if (s.refreshing) return 'refreshing';
  if (s.last_refresh && !s.last_refresh.ok) return 'error';
  if (s.showing_now_playing && s.address_until) return 'address';
  if (s.showing_now_playing) return 'playing';
  if (s.photos.total === 0) return 'empty';
  if (!s.current_photo) return 'preparing';
  return 'showing';
}

const STATUS: Record<Phase, { mark: 'ok' | 'busy' | 'error' | 'off'; words: string }> = {
  empty: { mark: 'off', words: 'No photos yet' },
  preparing: { mark: 'busy', words: 'Preparing the first photo' },
  refreshing: { mark: 'busy', words: 'Refreshing the panel' },
  error: { mark: 'error', words: 'The last refresh failed' },
  address: { mark: 'ok', words: 'Showing the web address' },
  playing: { mark: 'ok', words: 'Showing what plays' },
  showing: { mark: 'ok', words: 'Showing your photos' },
};

/** For kinds that have no panel layout yet: a note that says so. */
export function nowScreen(): Screen {
  const img = h('img', { alt: '', decoding: 'async' });
  const frameEmpty = h('div', { class: 'empty' });
  const band = h('div', { class: 'refresh-band', hidden: true });
  const frame = h('div', { class: 'frame landscape' }, img, frameEmpty, band);

  const status = h('p', { class: 'status-line', role: 'status' });
  const title = h('div');
  const notice = h('div');
  const credits = h('dl', { class: 'credits' });
  const nextBtn = h('button', { type: 'button', class: 'btn' }, svg(icons.next), 'Next photo');
  nextBtn.addEventListener('click', () =>
    busy(nextBtn, 'Asking the frame', async () => {
      await api('POST', '/actions/next-photo');
      toast('The next photo is on its way.');
    }),
  );
  const allLink = h('a', { href: '#/photos', class: 'btn secondary' }, 'All photos');

  const el = h(
    'main',
    { class: 'now' },
    h('h1', { class: 'sr-only' }, 'Now on the frame'),
    frame,
    h('section', { class: 'label-block', 'aria-label': 'On the frame' }, status, title, notice, credits, h('div', { class: 'actions' }, nextBtn, allLink)),
  );

  let shownKey = '';
  let lastPhase: Phase | null = null;

  function setImage(s: State): void {
    const key = `${s.showing_now_playing ? 'np' : s.current_photo}-${s.shown_at}-${s.orientation}`;
    if (!s.current_photo && !s.showing_now_playing) {
      img.hidden = true;
      shownKey = '';
      return;
    }
    if (key === shownKey) return;
    shownKey = key;
    const next = new Image();
    next.onload = () => {
      img.src = next.src;
      img.hidden = false;
    };
    next.onerror = () => {
      img.hidden = true;
    };
    // Ask for the displayed size: the server scales the dither smoothly.
    const width = Math.round((frame.clientWidth || 800) * Math.min(2, window.devicePixelRatio || 1));
    next.src = `/api/v1/preview/current.png?w=${width}&v=${encodeURIComponent(key)}`;
    img.alt = s.address_until
      ? 'The web address and its QR code, as it shows on the frame'
      : s.showing_now_playing
      ? s.now_playing
        ? `${s.now_playing.item.title}, as it shows on the frame`
        : 'What plays, as it shows on the frame'
      : s.current
        ? `${catNo(s.current.number)}, ${s.current.name}, as it shows on the frame`
        : 'The photo on the frame';
  }

  function renderBand(s: State): void {
    const r = s.refreshing;
    band.hidden = !r;
    if (!r) return;
    const elapsed = (Date.now() - r.started_ms) / 1000;
    const left = Math.max(0, r.expected_seconds - elapsed);
    const fraction = Math.min(1, elapsed / Math.max(1, r.expected_seconds));
    const spin = svg(disc, 'disc');
    spin.style.setProperty('--rpm-period', `${speedInfo(r.speed).period}s`);
    if (!band.firstChild) {
      replace(band, spin, h('span', { class: 'words' }), h('span', { class: 'bar', 'aria-hidden': 'true' }, h('i')));
    }
    const words = band.querySelector('.words')!;
    const incoming = data.photos?.find(p => p.id === r.photo);
    const what = r.now_playing ? 'Now playing' : incoming ? `${catNo(incoming.number)} next` : 'Next photo';
    words.textContent = left > 1 ? `${what} · about ${Math.ceil(left)} s` : `${what} · almost done`;
    (band.querySelector('.bar i') as HTMLElement).style.transform = `scaleX(${fraction})`;
    (band.querySelector('.disc') as SVGElement).style.setProperty('--rpm-period', `${speedInfo(r.speed).period}s`);
  }

  function renderEmpty(p: Phase): void {
    if (p === 'empty') {
      replace(
        frameEmpty,
        h('h2', null, 'An empty frame'),
        h('p', { class: 'mute' }, 'Add photos and Gatefold shows them one after another.'),
        h('a', { class: 'btn', href: '#/photos' }, svg(icons.plus), 'Add photos'),
      );
      frameEmpty.hidden = false;
    } else if (p === 'preparing' || (p === 'refreshing' && img.hidden)) {
      replace(frameEmpty, h('p', { class: 'mute' }, p === 'refreshing' ? 'The first photo is going to the panel.' : 'Gatefold is preparing your photos for the panel.'));
      frameEmpty.hidden = false;
    } else {
      frameEmpty.hidden = !img.hidden;
      if (img.hidden) replace(frameEmpty, h('p', { class: 'mute' }, 'The preview shows after the next refresh.'));
    }
  }

  function update(): void {
    const s = data.state;
    if (!s) return;
    const p = phase(s);
    frame.className = `frame ${s.orientation}`;
    setImage(s);
    renderBand(s);
    renderEmpty(p);

    if (status.dataset.phase !== p) {
      const st = STATUS[p];
      status.dataset.phase = p;
      replace(status, mark(st.mark), st.words);
    }

    if (s.current && !s.showing_now_playing) {
      replace(title, h('div', { class: 'cat cat-xl' }, catNo(s.current.number)), h('p', { class: 'name' }, s.current.name));
    } else {
      replace(title);
    }

    if (p === 'error' && s.last_refresh) {
      replace(
        notice,
        h(
          'div',
          { class: 'notice error', role: 'alert' },
          mark('error'),
          h('div', null, h('strong', null, 'The panel did not refresh.'), h('p', { class: 'small' }, s.last_refresh.error ?? 'No reason was given.', ' Gatefold tries again in one minute.')),
        ),
      );
    } else if (s.now_playing) {
      const np = s.now_playing;
      const key = `${np.account}:${np.item.id}`;
      if (notice.dataset.key !== key || notice.dataset.paused !== String(np.paused)) {
        notice.dataset.key = key;
        notice.dataset.paused = String(np.paused);
        const art = h('img', { class: 'np-art', alt: '', decoding: 'async', src: `/api/v1/accounts/${np.account}/art?v=${encodeURIComponent(np.item.id)}` });
        art.onerror = () => art.remove();
        replace(
          notice,
          h(
            'a',
            { class: 'np-card', href: '#/services' },
            art,
            h(
              'div',
              { class: 'np-words' },
              h('p', { class: 'status-line small' }, mark(np.paused ? 'busy' : 'ok'), np.paused ? `Paused on ${np.provider_name}` : `Playing on ${np.provider_name}`),
              h('strong', null, np.item.title),
              np.item.subtitle ? h('span', null, np.item.subtitle) : null,
            ),
          ),
        );
      }
    } else {
      delete notice.dataset.key;
      replace(notice);
    }

    const rows: [string, Node | string][] = [];
    const q = data.settings?.quiet;
    const quiet = s.quiet !== 'off' && q;
    if (s.address_until) {
      rows.push(['Address screen', `Until ${clockText(s.address_until)} · Push a button to close it`]);
    }
    const until = s.quiet_until ? clockText(s.quiet_until) : q ? q.end : '';
    if (quiet) {
      rows.push(['Quiet hours', s.quiet === 'all' ? `No refreshes until ${until}` : `No new photos until ${until}`]);
    }
    if (s.photos_until) {
      rows.push(['Now playing', `Off until ${clockText(s.photos_until)} · Push the button again to turn it on`]);
    }
    if (s.address_until) {
      rows.push(['Next photo', s.now_playing ? 'When playback stops' : 'After the address screen']);
    } else if (quiet && !s.showing_now_playing) {
      // Nothing more: the quiet-hours row says when the slideshow continues.
    } else if (s.showing_now_playing) {
      rows.push(['Next photo', 'When playback stops']);
    } else if (s.refreshing) {
      rows.push(['Next photo', 'After this refresh']);
    } else if (s.next_photo_at && s.photos.ready > 1) {
      rows.push(['Next photo', `${untilText(s.next_photo_at)} · ${clockText(s.next_photo_at)}`]);
    } else if (s.photos.ready === 1) {
      rows.push(['Next photo', 'Add more photos for a slideshow']);
    }
    const lr = s.last_refresh;
    if (lr && lr.ok && !lr.skipped && lr.seconds > 0) {
      const speed = speedInfo(lr.speed);
      const at = s.panel.refresh_times.length > 1 ? ` at ${speed.rpm}` : '';
      rows.push(['Last refresh', `${secondsText(lr.seconds)}${at}${s.shown_at ? ` · ${agoText(s.shown_at)}` : ''}`]);
    }
    const counts: string[] = [`${s.photos.ready} ready`];
    if (s.photos.queued) counts.push(`${s.photos.queued} preparing`);
    if (s.photos.failed) counts.push(`${s.photos.failed} failed`);
    rows.push(['Photos', s.photos.total ? counts.join(' · ') : 'None']);
    rows.push(['Frame', `${s.orientation === 'portrait' ? 'Portrait' : 'Landscape'} · ${s.panel.width}\u00a0×\u00a0${s.panel.height}`]);
    const u = s.update;
    if (u.busy === 'downloading' || u.busy === 'restarting') {
      rows.push(['Update', `Installing ${u.available?.version ?? ''} · The frame restarts`]);
    } else if (u.available) {
      rows.push(['Update', h('a', { href: '#/settings/updates' }, `Gatefold ${u.available.version} is available`)]);
    }
    replace(credits, rows.map(([k, v]) => [h('dt', null, k), h('dd', null, v)]));

    const canNext = s.photos.ready > 0 && !s.refreshing && !s.showing_now_playing;
    nextBtn.disabled = !canNext;
    nextBtn.title = s.address_until
      ? s.now_playing
        ? 'Photos come back when playback stops'
        : 'Photos come back after the address screen'
      : s.showing_now_playing
      ? 'Photos come back when playback stops'
      : s.refreshing
        ? 'Wait for the refresh to complete'
        : s.photos.ready
          ? ''
          : 'Add a photo first';
    allLink.textContent = s.photos.total ? `All ${plural(s.photos.total, 'photo')}` : 'Add photos';

    if (lastPhase === 'refreshing' && (p === 'showing' || p === 'playing')) {
      img.animate?.([{ opacity: 0.4 }, { opacity: 1 }], { duration: 500, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' });
    }
    lastPhase = p;
  }

  const stopTick = everySecond(() => {
    const s = data.state;
    if (!s) return;
    if (s.refreshing) renderBand(s);
    if (s.next_photo_at && !s.refreshing) update();
  });

  update();
  return { el, update, destroy: stopTick, title: 'Now' };
}

// Photos: upload, and the catalogue of photos for the slideshow.

import { upload, type Orientation, type Photo } from './api';
import { data, imageVersion, reload } from './data';
import { h, replace, svg } from './dom';
import { catNo, plural } from './format';
import { icons } from './icons';
import { mark, toast, type Screen } from './ui';

export const MAX_UPLOAD = 50 * 1024 * 1024;
const ACCEPT = 'image/jpeg,image/png,image/webp,image/heic,image/heif,.heic,.heif';

export function thumbUrl(p: Photo, o: Orientation): string {
  return `/api/v1/photos/${p.id}/thumb.png?orientation=${o}&v=${imageVersion(p)}`;
}

/** The upload button: a label around a file input, so one tap opens the
 * camera roll on a phone. */
export function uploadButton(onFiles: (files: File[]) => void, label = 'Add photos'): HTMLElement {
  const input = h('input', {
    type: 'file',
    accept: ACCEPT,
    multiple: true,
    'aria-label': label,
    onchange: () => {
      const files = Array.from(input.files ?? []);
      input.value = '';
      if (files.length) onFiles(files);
    },
  });
  return h('div', { class: 'upload' }, h('span', { class: 'btn', 'aria-hidden': 'true' }, svg(icons.plus), label), input);
}

function tile(p: Photo, o: Orientation, onFrame: boolean): HTMLElement {
  const pic = h('div', { class: `pic ${o}` });
  let fileLine = p.name;
  if (p.status === 'ready' && p.thumb) {
    pic.append(h('img', { src: thumbUrl(p, o), alt: '', loading: 'lazy', decoding: 'async' }));
  } else if (p.status === 'failed') {
    pic.append(h('div', { class: 'state' }, mark('error'), 'Cannot use this file'));
    fileLine = p.name;
  } else {
    pic.append(h('div', { class: 'skeleton' }), h('div', { class: 'state' }, mark('busy'), p.status === 'processing' ? 'Preparing' : 'In the queue'));
  }
  if (onFrame) pic.append(h('span', { class: 'tag' }, 'On the frame'));
  else if (!p.enabled) pic.append(h('span', { class: 'tag off' }, 'Off'));

  const state = p.status === 'failed' ? 'failed' : p.status !== 'ready' ? 'being prepared' : p.enabled ? 'in the slideshow' : 'not in the slideshow';
  return h(
    'li',
    null,
    h(
      'a',
      { class: `tile ${p.enabled ? '' : 'off'}`, href: `#/photos/${p.id}`, 'aria-label': `${catNo(p.number)}, ${p.name}, ${state}${onFrame ? ', on the frame now' : ''}` },
      pic,
      h(
        'div',
        { class: 'meta' },
        h('div', { class: 'row' }, h('span', { class: 'cat' }, catNo(p.number))),
        h('span', { class: 'file' }, fileLine),
      ),
    ),
  );
}

export function photosScreen(): Screen {
  const sub = h('p', { class: 'sub' });
  const uploads = h('ul', { class: 'uploads', 'aria-live': 'polite' });
  const counts = h('p', { class: 'counts' });
  const grid = h('ul', { class: 'grid', 'aria-label': 'Photos' });
  const empty = h('div', { class: 'empty-crate', hidden: true });
  let tiles = new Map<string, { key: string; li: HTMLElement }>();

  async function send(files: File[]): Promise<void> {
    const big = files.filter(f => f.size > MAX_UPLOAD);
    const ok = files.filter(f => f.size <= MAX_UPLOAD);
    if (big.length) toast(`${big.map(f => f.name).join(', ')}: larger than 50 MB. Gatefold cannot use ${big.length === 1 ? 'it' : 'them'}.`, 'error');
    if (!ok.length) return;
    const bar = h('i');
    const pct = h('span', { class: 'mute' }, '0 %');
    const row = h('li', null, h('span', null, `Uploading ${plural(ok.length, 'photo')}`), pct, h('span', { class: 'bar', 'aria-hidden': 'true' }, bar));
    bar.style.transform = 'scaleX(0)';
    uploads.append(row);
    try {
      const sent = await upload(ok, ({ loaded, total }) => {
        const f = total ? loaded / total : 0;
        bar.style.transform = `scaleX(${f})`;
        pct.textContent = `${Math.round(f * 100)} %`;
      });
      // Gatefold does not add a file that is already in the crate.
      const added = sent.filter(p => !p.duplicate).length;
      const old = sent.length - added;
      if (!old) toast(`${plural(added, 'photo')} added. Gatefold is preparing ${added === 1 ? 'it' : 'them'} for the panel.`);
      else if (added) toast(`${plural(added, 'photo')} added. ${old} other ${old === 1 ? 'photo was' : 'photos were'} already in the crate.`);
      else toast(old === 1 ? 'This photo is already in the crate.' : `These ${old} photos are already in the crate.`);
      void reload();
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
      // The photos before the error are in the crate.
      void reload();
    } finally {
      row.remove();
    }
  }

  const head = h(
    'div',
    { class: 'screen-head' },
    h('div', null, h('h1', null, 'Photos'), sub),
    h('div', { class: 'head-action' }, uploadButton(send)),
  );

  const el = h('main', null, head, uploads, counts, empty, grid);

  function update(): void {
    const photos = data.photos;
    const s = data.state;
    if (!photos || !s) return;
    const o = s.orientation;
    const ready = photos.filter(p => p.status === 'ready');
    const on = ready.filter(p => p.enabled).length;
    const off = ready.length - on;
    const preparing = photos.filter(p => p.status === 'queued' || p.status === 'processing').length;
    const failed = photos.filter(p => p.status === 'failed').length;

    sub.textContent = photos.length ? `${plural(photos.length, 'photo')} in the crate` : 'The crate is empty';

    const parts: Node[] = [h('span', null, mark('ok'), `${on} in the slideshow`)];
    if (off) parts.push(h('span', null, mark('off'), `${off} off`));
    if (preparing) parts.push(h('span', null, mark('busy'), `${preparing} preparing`));
    if (failed) parts.push(h('span', null, mark('error'), `${failed} failed`));
    replace(counts, parts);
    counts.hidden = photos.length === 0;

    empty.hidden = photos.length > 0;
    if (!photos.length && !empty.firstChild) {
      replace(
        empty,
        svg(icons.photos),
        h('h2', null, 'No photos yet'),
        h('p', { class: 'mute' }, 'Add photos from your phone or computer: JPEG, PNG, WebP or HEIC, up to 50 MB each. Gatefold prepares each photo for the panel, then shows them one after another.'),
        uploadButton(send, 'Choose photos'),
      );
    }

    // Keep the tiles that did not change, so their images do not load again.
    const newest = [...photos].sort((a, b) => b.number - a.number);
    const next = new Map<string, { key: string; li: HTMLElement }>();
    const items = newest.map(p => {
      const key = [p.status, p.enabled, p.prepared, o, p.id === s.current_photo, p.name].join('|');
      const old = tiles.get(p.id);
      const li = old && old.key === key ? old.li : tile(p, o, p.id === s.current_photo);
      next.set(p.id, { key, li });
      return li;
    });
    tiles = next;
    grid.replaceChildren(...items);
  }

  update();
  return { el, update, title: 'Photos' };
}

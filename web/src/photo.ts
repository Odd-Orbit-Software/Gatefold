// One photo: the two frames, the crop (focus point), the colour method, and
// the actions.

import { api, sentence, type DitherMode, type Orientation, type Photo } from './api';
import { data, removePhoto, updatePhoto } from './data';
import { h, replace, svg } from './dom';
import { DITHER, agoText, catNo, inkCount } from './format';
import { icons } from './icons';
import { thumbUrl } from './photos';
import { busy, button, mark, segmented, toast, type Screen } from './ui';

/** The part of the source that the frame shows, as fractions of the source.
 * The same as `Fit::Cover` in crates/gatefold-render/src/fit.rs. */
export function cropWindow(iw: number, ih: number, o: Orientation, focus: [number, number]) {
  const pw = data.state?.panel.width ?? 4;
  const ph = data.state?.panel.height ?? 3;
  const [tw, th] = o === 'landscape' ? [pw, ph] : [ph, pw];
  const scale = Math.max(tw / iw, th / ih);
  const cw = Math.min(iw, tw / scale);
  const ch = Math.min(ih, th / scale);
  const x = Math.min(Math.max(focus[0] * iw - cw / 2, 0), iw - cw);
  const y = Math.min(Math.max(focus[1] * ih - ch / 2, 0), ih - ch);
  return { x: x / iw, y: y / ih, w: cw / iw, h: ch / ih };
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

function cropEditor(photo: Photo, o: Orientation, onSave: (focus: [number, number]) => Promise<void>): HTMLElement {
  let focus: [number, number] = [...photo.focus[o]];
  const img = h('img', { src: `/api/v1/photos/${photo.id}/source.jpg?v=${photo.number}`, alt: '', draggable: false });
  const win = h('div', { class: 'window' });
  const dot = svg(icons.focus, 'focus');
  const box = h(
    'div',
    {
      class: 'crop',
      tabIndex: 0,
      role: 'slider',
      'aria-label': `Focus point for the ${o} frame. Use the arrow keys to move it.`,
      'aria-valuetext': '',
    },
    img,
    win,
    dot,
  );

  function draw(): void {
    const iw = img.naturalWidth || 4;
    const ih = img.naturalHeight || 3;
    const c = cropWindow(iw, ih, o, focus);
    Object.assign(win.style, { left: `${c.x * 100}%`, top: `${c.y * 100}%`, width: `${c.w * 100}%`, height: `${c.h * 100}%` });
    Object.assign((dot as unknown as HTMLElement).style, { left: `${focus[0] * 100}%`, top: `${focus[1] * 100}%` });
    box.setAttribute('aria-valuetext', `${Math.round(focus[0] * 100)} % from the left, ${Math.round(focus[1] * 100)} % from the top`);
  }
  img.addEventListener('load', draw);

  let saveTimer = 0;
  let saved = [...focus].join();
  function scheduleSave(delay: number): void {
    window.clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      const key = focus.join();
      if (key === saved) return;
      saved = key;
      void onSave([...focus]);
    }, delay);
  }

  function fromPointer(e: PointerEvent): void {
    const r = img.getBoundingClientRect();
    focus = [clamp01((e.clientX - r.left) / r.width), clamp01((e.clientY - r.top) / r.height)];
    draw();
  }

  box.addEventListener('pointerdown', e => {
    box.setPointerCapture(e.pointerId);
    box.classList.add('dragging');
    fromPointer(e);
  });
  box.addEventListener('pointermove', e => {
    if (box.hasPointerCapture(e.pointerId)) fromPointer(e);
  });
  const end = (e: PointerEvent) => {
    if (!box.hasPointerCapture(e.pointerId)) return;
    box.releasePointerCapture(e.pointerId);
    box.classList.remove('dragging');
    scheduleSave(150);
  };
  box.addEventListener('pointerup', end);
  box.addEventListener('pointercancel', end);
  box.addEventListener('keydown', e => {
    const step = e.shiftKey ? 0.1 : 0.02;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    const m = moves[e.key];
    if (!m) return;
    e.preventDefault();
    focus = [clamp01(focus[0] + m[0]), clamp01(focus[1] + m[1])];
    draw();
    scheduleSave(700);
  });
  draw();
  return box;
}

/** Why the photo has its colour method, in words. */
function methodReason(p: Photo, used: string, setting: DitherMode): string {
  if (p.dither) return `This photo uses ${used}, because you chose it for this photo.`;
  if (setting !== 'auto' || p.colourfulness === null) return `This photo uses ${used}, from the setting.`;
  const c = Math.round(p.colourfulness);
  if (p.dither_used === 'gatefold' && c >= AUTO_LIMIT) {
    return `Auto chose ${used}: Pimoroni shows some colours of this photo as white.`;
  }
  return p.dither_used === 'gatefold'
    ? `Auto chose ${used}: this photo is muted (colourfulness ${c}, below ${AUTO_LIMIT}).`
    : `Auto chose ${used}: this photo is colourful (colourfulness ${c}, ${AUTO_LIMIT} or more).`;
}

/** The same as AUTO_MUTED_BELOW in crates/gatefold/src/store.rs. */
const AUTO_LIMIT = 30;

export function photoScreen(id: string): Screen {
  const el = h('main');
  let editOrientation: Orientation | null = null;
  let lastKey = '';
  let confirmDelete = false;

  async function patch(body: Record<string, unknown>, done: string): Promise<void> {
    try {
      const p = await api<Photo>('PATCH', `/photos/${id}`, body);
      updatePhoto(p);
      toast(done);
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }

  function render(p: Photo): void {
    const s = data.state!;
    const settings = data.settings!;
    const o = s.orientation;
    const eo = editOrientation ?? o;
    const onFrame = s.current_photo === p.id;
    const ready = p.status === 'ready';
    const preparing = p.status === 'queued' || p.status === 'processing';

    // The two frames.
    const fig = (fo: Orientation) =>
      h(
        'figure',
        { class: fo === o ? 'current' : '' },
        h(
          'div',
          { class: `pic ${fo}` },
          ready ? h('img', { src: thumbUrl(p, fo), alt: `${catNo(p.number)} as a ${fo} frame` }) : h('div', { class: 'skeleton' }),
        ),
        h('figcaption', null, fo === 'landscape' ? 'Landscape' : 'Portrait', fo === o ? ' · in use' : ''),
      );
    const frames = h(
      'section',
      { class: 'panel-section', 'aria-labelledby': 'frames-h' },
      h('header', null, h('h2', { id: 'frames-h' }, 'On the frame'), h('p', null, `The photo in the ${inkCount()} panel colours, for each orientation.`)),
      h('div', { class: 'previews' }, fig('landscape'), fig('portrait')),
    );

    // The crop.
    let crop: HTMLElement;
    if (p.status === 'failed') {
      crop = h(
        'div',
        { class: 'notice error', role: 'alert' },
        mark('error'),
        h('div', null, h('strong', null, 'Gatefold cannot use this file.'), h('p', { class: 'small' }, p.error ? sentence(p.error) : 'The file is not a photo that Gatefold can read.', ' Delete it, then upload a JPEG, PNG, WebP or HEIC file.')),
      );
    } else if (settings.slideshow.fit === 'fit') {
      crop = h(
        'section',
        { class: 'panel-section' },
        h('header', null, h('h2', null, 'Crop'), h('p', null, 'The slideshow shows each whole photo, with borders. To crop photos, set Fit to “Fill the frame” in ', h('a', { href: '#/settings' }, 'Settings'), '.')),
      );
    } else {
      const editor = cropEditor(p, eo, async focus => {
        await patch({ focus: { [eo]: focus } }, `Gatefold is preparing the new ${eo} crop.`);
      });
      crop = h(
        'section',
        { class: 'panel-section', 'aria-labelledby': 'crop-h' },
        h(
          'header',
          null,
          h('h2', { id: 'crop-h' }, 'Crop'),
          h('p', null, 'Tap or drag on the photo to choose the part to keep. The frame keeps the window around that point.'),
        ),
        segmented<Orientation>(
          'crop-o',
          'Crop for',
          [
            { value: 'landscape', label: [svg(icons.landscape), 'Landscape'] },
            { value: 'portrait', label: [svg(icons.portrait), 'Portrait'] },
          ],
          eo,
          v => {
            editOrientation = v;
            lastKey = '';
            update();
          },
        ),
        editor,
        preparing ? h('p', { class: 'status-line small' }, mark('busy'), 'Preparing the photo again. This takes about 15 seconds.') : null,
      );
    }

    // The side: slideshow, colour method, actions.
    const enabled = h('input', {
      type: 'checkbox',
      checked: p.enabled,
      onchange: () => void patch({ enabled: enabled.checked }, enabled.checked ? 'The photo is in the slideshow.' : 'The photo is out of the slideshow.'),
    });

    const current: DitherMode | 'setting' = p.dither ?? 'setting';
    const used = p.dither_used ? DITHER[p.dither_used].name : null;
    const settingName = DITHER[settings.dither].name;
    const methodChoices: { value: DitherMode | 'setting'; t: string; d: string }[] = [
      { value: 'setting', t: `Use the setting (${settingName})`, d: 'Change it for all photos in Settings.' },
      { value: 'pimoroni', t: 'Pimoroni', d: DITHER.pimoroni.what },
      { value: 'gatefold', t: 'Gatefold', d: DITHER.gatefold.what },
    ];
    const method = h(
      'fieldset',
      { class: 'choices' },
      h('legend', { class: 'sr-only' }, 'Colour method'),
      methodChoices.map(c =>
        h(
          'label',
          { class: 'choice' },
          h('input', {
            type: 'radio',
            name: 'dither',
            value: c.value,
            checked: c.value === current,
            onchange: () => void patch({ dither: c.value === 'setting' ? null : c.value }, 'Gatefold is preparing the photo with the new colour method.'),
          }),
          h('span', { class: 't' }, c.t),
          h('span', { class: 'd' }, c.d),
        ),
      ),
    );

    const showBtn = button(onFrame ? 'On the frame now' : 'Show on the frame now', { disabled: !ready || !p.enabled || onFrame }, icons.next);
    showBtn.title = onFrame ? 'This photo is on the frame now' : !p.enabled ? 'Put the photo in the slideshow first' : !ready ? 'Wait until the photo is ready' : '';
    showBtn.addEventListener('click', () =>
      busy(showBtn, 'Asking the frame', async () => {
        await api('POST', `/photos/${id}/show`);
        toast(s.refreshing ? 'The photo shows after the refresh in progress.' : 'The photo is going to the panel.');
      }),
    );

    const delBtn = button(confirmDelete ? 'Delete it. This cannot be undone' : 'Delete photo', { class: `btn danger ${confirmDelete ? 'confirm' : ''}` }, icons.trash);
    delBtn.addEventListener('click', () => {
      if (!confirmDelete) {
        confirmDelete = true;
        lastKey = '';
        update();
        window.setTimeout(() => {
          if (confirmDelete) {
            confirmDelete = false;
            lastKey = '';
            update();
          }
        }, 5000);
        return;
      }
      void busy(delBtn, 'Deleting', async () => {
        await api('DELETE', `/photos/${id}`);
        removePhoto(id);
        toast(`${catNo(p.number)} is deleted.`);
        location.hash = '#/photos';
      });
    });

    const status = onFrame
      ? h('p', { class: 'status-line' }, mark('ok'), 'On the frame now')
      : ready
        ? null
        : p.status === 'failed'
          ? h('p', { class: 'status-line' }, mark('error'), 'Cannot use this file')
          : h('p', { class: 'status-line' }, mark('busy'), 'Preparing for the panel');

    const head = h('div', { class: 'detail-head' }, h('div', { class: 'cat cat-xl' }, catNo(p.number)), h('p', { class: 'name' }, p.name), h('p', { class: 'mute small' }, `Added ${agoText(p.added)}`), status);
    const side = h(
      'div',
      { class: 'controls stack' },
      p.status !== 'failed'
        ? h(
            'section',
            { class: 'panel-section', 'aria-labelledby': 'show-h' },
            h('h2', { id: 'show-h', class: 'sr-only' }, 'Slideshow'),
            h('label', { class: 'switch' }, h('span', null, h('strong', null, 'In the slideshow'), h('br'), h('span', { class: 'mute small' }, 'Off: Gatefold keeps the photo, but does not show it.')), enabled),
            showBtn,
          )
        : null,
      p.status !== 'failed'
        ? h(
            'section',
            { class: 'panel-section', 'aria-labelledby': 'method-h' },
            h('header', null, h('h2', { id: 'method-h' }, 'Colour method'), used ? h('p', null, methodReason(p, used, settings.dither)) : null),
            method,
          )
        : null,
      h('section', { class: 'panel-section' }, h('div', { class: 'actions' }, delBtn)),
    );

    replace(
      el,
      h('a', { class: 'link-btn back', href: '#/photos' }, svg(icons.back), 'Photos'),
      h('h1', { class: 'sr-only' }, `${catNo(p.number)}, ${p.name}`),
      h('div', { class: 'detail' }, head, h('div', { class: 'main stack' }, crop, p.status === 'failed' ? null : frames), side),
    );
  }

  function update(): void {
    const p = data.photos?.find(x => x.id === id);
    if (!data.state || !data.settings || !data.photos) return;
    if (!p) {
      replace(el, h('a', { class: 'link-btn back', href: '#/photos' }, svg(icons.back), 'Photos'), h('h1', null, 'No photo'), h('p', { class: 'mute lead' }, 'This photo is not in Gatefold. Somebody deleted it, or the link is wrong.'));
      return;
    }
    // Draw again only when something on this page changed, so that a drag
    // in the crop editor is not interrupted.
    const key = JSON.stringify([p, data.state.orientation, data.state.current_photo, !!data.state.refreshing, data.settings.dither, data.settings.slideshow.fit, editOrientation, confirmDelete]);
    if (key === lastKey) return;
    const active = el.querySelector('.crop.dragging');
    if (active) return;
    lastKey = key;
    render(p);
  }

  update();
  return { el, update, title: 'Photo' };
}

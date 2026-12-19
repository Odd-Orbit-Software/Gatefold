// Services: the linked accounts, as records in a crate. The record nearest
// the front (number 1) wins when two accounts play at the same time.

import { api, type Account, type LinkStep, type ProviderSlug, type StepReply } from './api';
import { data, reload, subscribe } from './data';
import { h, replace, svg } from './dom';
import { icons } from './icons';
import { busy, button, mark, toast, type Screen } from './ui';

const SERVICES: { slug: ProviderSlug; name: string; what: string }[] = [
  { slug: 'spotify', name: 'Spotify', what: 'Music and podcasts. You make a small Spotify app one time.' },
  { slug: 'subsonic', name: 'Navidrome', what: 'Music from your own server. Other Subsonic servers also work.' },
  { slug: 'jellyfin', name: 'Jellyfin', what: 'Music, films and TV from your own server.' },
  { slug: 'plex', name: 'Plex', what: 'Music, films and TV. You type a code at plex.tv/link.' },
  { slug: 'audiobookshelf', name: 'Audiobookshelf', what: 'Audiobooks and podcasts from your own server.' },
  { slug: 'lastfm', name: 'Last.fm', what: 'Music from TIDAL, YouTube Music and other apps that send tracks to Last.fm. You make a Last.fm API key one time.' },
  { slug: 'listenbrainz', name: 'ListenBrainz', what: 'Music from TIDAL, YouTube Music and other apps that send tracks to ListenBrainz. You type only your username.' },
];

function statusWords(a: Account): { kind: 'ok' | 'busy' | 'error' | 'off' | ''; text: string } {
  const what = a.item ? [a.item.title, a.item.subtitle].filter(Boolean).join(' · ') : '';
  switch (a.state) {
    case 'playing':
      return { kind: 'ok', text: what ? `Playing: ${what}` : 'Playing' };
    case 'paused':
      return { kind: 'busy', text: what ? `Paused: ${what}` : 'Paused' };
    case 'idle':
      return { kind: '', text: 'Nothing plays' };
    case 'starting':
      return { kind: '', text: 'Connecting' };
    case 'needs_login':
      return { kind: 'error', text: 'Log in again' };
    case 'error':
      return { kind: 'error', text: a.error ?? 'Gatefold cannot read this account' };
    case 'off':
      return { kind: 'off', text: 'Off: Gatefold does not read this account' };
  }
}

async function saveOrder(ids: string[]): Promise<void> {
  try {
    await api('PUT', '/accounts/order', { ids });
    await reload();
  } catch (e) {
    toast(e instanceof Error ? e.message : String(e), 'error');
    await reload();
  }
}

export function servicesScreen(): Screen {
  const head = h('div', { class: 'screen-head' });
  const body = h('div', { class: 'stack' });
  const el = h('main', { class: 'services' }, head, body);
  let open: string | null = null;
  let linking: LinkPanel | null = null;
  let dragging = false;

  function render(): void {
    const accounts = data.accounts ?? [];
    const holder = accounts.find(a => a.has_screen);
    replace(
      head,
      h(
        'div',
        null,
        h('h1', null, 'Services'),
        h('p', { class: 'sub' }, accounts.length === 0 ? 'Nothing is linked yet' : holder ? `${holder.provider_name} has the frame` : `${accounts.length} linked · nothing plays`),
      ),
    );
    if (linking) return;
    if (dragging || el.contains(document.activeElement) && document.activeElement?.matches('input[type=text]')) return;
    const linkBtn = button('Link an account', { class: 'btn' }, icons.plus);
    linkBtn.onclick = () => startLinking(null, null);
    replace(
      body,
      h(
        'p',
        { class: 'lead' },
        'When a linked account plays, the frame shows the album art or the poster, then goes back to your photos. ',
        'If two accounts play at the same time, the record nearer the front of the crate wins.',
      ),
      accounts.length === 0 ? emptyCrate(linkBtn) : crate(accounts),
      accounts.length === 0 ? null : h('div', { class: 'actions' }, linkBtn),
      h('p', { class: 'mute small' }, 'The frame shows what plays, never the account names. Gatefold keeps passwords and tokens encrypted on the frame.'),
    );
  }

  function emptyCrate(linkBtn: HTMLButtonElement): HTMLElement {
    return h(
      'div',
      null,
      h('p', { class: 'crate-caption' }, h('span', null, 'The crate'), h('span', { class: 'mute' }, 'Empty')),
      h('div', { class: 'crate crate-empty' }, h('p', null, 'Link an account to show what plays. You can link more than one account of each service.'), linkBtn),
    );
  }

  function crate(accounts: Account[]): HTMLElement {
    const list = h('ol', { class: 'crate', 'aria-label': 'Linked accounts, front of the crate first' });
    accounts.forEach((a, i) => list.append(spine(a, i, accounts, list)));
    return h('div', null, h('p', { class: 'crate-caption' }, h('span', null, 'The crate'), h('span', { class: 'mute' }, 'Front of the crate wins')), list);
  }

  function move(accounts: Account[], from: number, to: number): void {
    if (to < 0 || to >= accounts.length || to === from) return;
    const ids = accounts.map(a => a.id);
    const [id] = ids.splice(from, 1);
    ids.splice(to, 0, id!);
    void saveOrder(ids);
  }

  function spine(a: Account, i: number, accounts: Account[], list: HTMLElement): HTMLElement {
    const st = statusWords(a);
    const isOpen = open === a.id;
    const grip = h(
      'button',
      { type: 'button', class: 'grip', 'aria-label': `Move ${a.provider_name} ${a.label}. Use the arrow keys, or drag.` },
      svg(icons.grip),
    );
    grip.onkeydown = e => {
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        move(accounts, i, i - 1);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        move(accounts, i, i + 1);
      }
    };
    const toggle = h(
      'button',
      { type: 'button', class: 'spine-main', 'aria-expanded': String(isOpen) },
      h('strong', null, a.provider_name),
      h('span', { class: 'who' }, a.label),
      h('span', { class: 'status-line small' }, mark(st.kind), h('span', null, st.text)),
      a.has_screen ? h('span', { class: 'on-frame small' }, 'On the frame') : null,
    );
    toggle.onclick = () => {
      open = isOpen ? null : a.id;
      render();
    };
    const li = h(
      'li',
      { class: `spine account ${a.has_screen ? 'front' : ''} ${a.enabled ? '' : 'disabled'} ${isOpen ? 'open' : ''}`, dataset: { id: a.id } },
      h('span', { class: 'slot', 'aria-hidden': 'true' }, String(i + 1)),
      toggle,
      grip,
      isOpen ? details(a, i, accounts) : null,
    );
    dragSort(grip, li, list, accounts);
    return li;
  }

  /** Drag a record by its grip. The list moves live; the order saves on release. */
  function dragSort(grip: HTMLElement, li: HTMLElement, list: HTMLElement, accounts: Account[]): void {
    grip.onpointerdown = e => {
      if (e.button !== 0) return;
      e.preventDefault();
      grip.setPointerCapture(e.pointerId);
      dragging = true;
      li.classList.add('dragging');
      const start = e.clientY;
      let lastY = start;
      grip.onpointermove = m => {
        lastY = m.clientY;
        const siblings = Array.from(list.children).filter(c => c !== li) as HTMLElement[];
        const before = siblings.find(s => {
          const r = s.getBoundingClientRect();
          return m.clientY < r.top + r.height / 2;
        });
        if (before) {
          if (li.nextElementSibling !== before) list.insertBefore(li, before);
        } else if (list.lastElementChild !== li) {
          list.append(li);
        }
      };
      const end = (): void => {
        grip.onpointermove = null;
        grip.onpointerup = null;
        grip.onpointercancel = null;
        li.classList.remove('dragging');
        dragging = false;
        const ids = Array.from(list.children).map(c => (c as HTMLElement).dataset.id!);
        const changed = ids.some((id, k) => id !== accounts[k]?.id);
        if (changed && Math.abs(lastY - start) > 4) void saveOrder(ids);
        else render();
      };
      grip.onpointerup = end;
      grip.onpointercancel = end;
    };
  }

  function details(a: Account, i: number, accounts: Account[]): HTMLElement {
    const name = h('input', { type: 'text', id: `label-${a.id}`, value: a.label, maxlength: 60, autocomplete: 'off' });
    const saveName = button('Save the name', { class: 'btn secondary' });
    saveName.onclick = () =>
      void busy(saveName, 'Saving', async () => {
        await api('PATCH', `/accounts/${a.id}`, { label: name.value });
        await reload();
        toast('Saved');
      });
    const enabled = h('input', { type: 'checkbox', checked: a.enabled, role: 'switch' });
    enabled.onchange = async () => {
      try {
        await api('PATCH', `/accounts/${a.id}`, { enabled: enabled.checked });
        await reload();
      } catch (e) {
        toast(e instanceof Error ? e.message : String(e), 'error');
      }
    };
    const up = button('Move to the front', { class: 'btn secondary', disabled: i === 0 }, icons.up);
    up.onclick = () => move(accounts, i, i - 1);
    const down = button('Move back', { class: 'btn secondary', disabled: i === accounts.length - 1 }, icons.down);
    down.onclick = () => move(accounts, i, i + 1);
    const relink = a.state === 'needs_login' || a.state === 'error' ? button('Link again', { class: 'btn' }) : null;
    if (relink) relink.onclick = () => startLinking(a.provider, a.id);
    let armed = false;
    const unlink = button('Unlink', { class: 'btn secondary danger-outline' }, icons.trash);
    unlink.onclick = () => {
      if (!armed) {
        armed = true;
        replace(unlink, svg(icons.trash), 'Unlink it. Gatefold deletes the login');
        unlink.classList.add('danger');
        return;
      }
      void busy(unlink, 'Unlinking', async () => {
        await api('DELETE', `/accounts/${a.id}`);
        open = null;
        await reload();
        toast('Unlinked');
      });
    };
    const facts = h(
      'dl',
      { class: 'credits small' },
      a.server ? [h('dt', null, 'Server'), h('dd', null, a.server)] : null,
      a.up_next?.length ? [h('dt', null, 'Up next'), h('dd', null, a.up_next.map(i => [i.title, i.subtitle].filter(Boolean).join(' · ')).join(', then '))] : null,
      h('dt', null, 'Requests'),
      h('dd', null, `${a.polls_last_hour} in the last hour`),
    );
    return h(
      'div',
      { class: 'spine-details stack' },
      a.error && a.state !== 'error' ? h('div', { class: 'notice error small' }, mark('error'), h('p', null, a.error)) : null,
      relink,
      facts,
      h('div', { class: 'field' }, h('label', { for: `label-${a.id}` }, 'Name in the web UI'), h('div', { class: 'row' }, name, saveName)),
      h('label', { class: 'switch' }, h('span', null, h('strong', null, 'Read this account'), h('br'), h('span', { class: 'mute small' }, 'Off: Gatefold keeps the login, but does not read the account.')), enabled),
      h('div', { class: 'row wrap' }, up, down),
      unlink,
    );
  }

  // ---- linking ----

  function startLinking(provider: ProviderSlug | null, replaceId: string | null): void {
    linking = new LinkPanel(body, replaceId, () => {
      linking = null;
      render();
    });
    if (provider) void linking.begin(provider);
    else linking.chooseService();
  }

  render();
  const off = subscribe(() => {
    render();
    linking?.refresh();
  });
  return {
    el,
    title: 'Services',
    destroy() {
      off();
      linking?.cancel(false);
    },
  };
}

class LinkPanel {
  private flow: string | null = null;
  private timer = 0;
  private provider: ProviderSlug | null = null;

  constructor(
    private root: HTMLElement,
    private replaceId: string | null,
    private done: () => void,
  ) {}

  refresh(): void {}

  private frame(title: string, ...children: (Node | null)[]): void {
    const cancel = button('Cancel', { class: 'btn secondary' }, icons.close);
    cancel.onclick = () => this.cancel(true);
    replace(
      this.root,
      h(
        'section',
        { class: 'link-panel stack', 'aria-labelledby': 'link-h' },
        h('div', { class: 'link-head' }, h('h2', { id: 'link-h', tabindex: '-1' }, title), cancel),
        ...children,
      ),
    );
    (this.root.querySelector('#link-h') as HTMLElement | null)?.focus();
  }

  chooseService(): void {
    this.frame(
      'Link an account',
      h('p', null, 'Select the service. You can link more than one account, also from the same service.'),
      h(
        'ul',
        { class: 'service-list' },
        SERVICES.map(s => {
          const b = h('button', { type: 'button', class: 'service' }, h('strong', null, s.name), h('span', { class: 'small mute' }, s.what));
          b.onclick = () => void this.begin(s.slug);
          return h('li', null, b);
        }),
      ),
    );
  }

  async begin(provider: ProviderSlug): Promise<void> {
    this.provider = provider;
    this.frame('Connecting', h('p', { class: 'mute' }, 'Gatefold starts the login.'));
    try {
      const r = await api<StepReply>('POST', '/accounts/link', { provider, replace: this.replaceId });
      this.show(r);
    } catch (e) {
      this.failed(e);
    }
  }

  private failed(e: unknown): void {
    window.clearTimeout(this.timer);
    const again = button('Try again', { class: 'btn' });
    again.onclick = () => (this.provider ? void this.begin(this.provider) : this.chooseService());
    this.frame('The login stopped', h('div', { class: 'notice error' }, mark('error'), h('p', null, e instanceof Error ? e.message : String(e))), again);
  }

  private async send(input: Record<string, string>, btn?: HTMLButtonElement): Promise<void> {
    if (!this.flow) return;
    const work = async () => {
      const r = await api<StepReply>('POST', `/accounts/link/${this.flow}`, { input });
      this.show(r);
    };
    try {
      if (btn) {
        btn.disabled = true;
        btn.classList.add('busy');
        replace(btn, 'Checking');
      }
      await work();
    } catch (e) {
      this.failed(e);
    }
  }

  private show(r: StepReply): void {
    window.clearTimeout(this.timer);
    if (r.result === 'linked') {
      this.flow = null;
      toast('Linked');
      void reload().then(() => this.done());
      return;
    }
    this.flow = r.flow;
    this.renderStep(r.step, r.error);
  }

  private renderStep(step: LinkStep, error?: string): void {
    const err = error ? h('div', { class: 'notice error', role: 'alert' }, mark('error'), h('p', null, error)) : null;
    if (step.type === 'form') {
      const form = h('form', { class: 'stack', novalidate: true });
      const inputs: HTMLInputElement[] = [];
      for (const f of step.fields) {
        const id = `f-${f.name}`;
        const input = h('input', {
          id,
          name: f.name,
          type: f.kind === 'password' ? 'password' : f.kind === 'url' ? 'url' : 'text',
          placeholder: f.placeholder,
          value: f.value ?? '',
          autocomplete: f.kind === 'password' ? 'current-password' : f.name === 'username' ? 'username' : 'off',
          autocapitalize: 'off',
          spellcheck: false,
          inputmode: f.kind === 'url' ? 'url' : undefined,
        });
        inputs.push(input);
        form.append(h('div', { class: 'field' }, h('label', { for: id }, f.label), input, f.help ? h('p', { class: 'help' }, f.help) : null));
      }
      const submit = h('button', { type: 'submit', class: 'btn' }, step.submit);
      form.append(err ?? '', submit);
      form.onsubmit = e => {
        e.preventDefault();
        const input: Record<string, string> = {};
        for (const i of inputs) input[i.name] = i.value;
        void this.send(input, submit);
      };
      this.frame(
        step.title,
        h('p', null, step.intro),
        step.steps?.length ? h('ol', { class: 'howto' }, step.steps.map(s => h('li', null, s))) : null,
        ...(step.copy ?? []).map(c => copyRow(c.label, c.value)),
        step.link ? h('a', { class: 'btn secondary', href: step.link[0], target: '_blank', rel: 'noopener noreferrer' }, svg(icons.open), step.link[1]) : null,
        form,
      );
      const firstEmpty = inputs.find(i => !i.value) ?? inputs[0];
      if (error && firstEmpty) firstEmpty.focus();
      return;
    }
    if (step.type === 'show_code') {
      this.frame(
        step.title,
        h('p', null, step.intro),
        h('p', { class: 'link-code', 'aria-label': `Code ${step.code.split('').join(' ')}` }, step.code),
        h('a', { class: 'btn', href: step.url, target: '_blank', rel: 'noopener noreferrer' }, svg(icons.open), 'Open plex.tv/link'),
        err,
        h('p', { class: 'status-line small', role: 'status' }, mark('busy'), 'Gatefold waits for the code. This page continues when you are done.'),
      );
      this.timer = window.setTimeout(() => void this.send({}), step.poll_seconds * 1000);
      return;
    }
    const form = h('form', { class: 'stack' });
    const name = 'choice';
    form.append(
      h(
        'fieldset',
        { class: 'choices' },
        h('legend', { class: 'sr-only' }, step.title),
        step.options.map((o, k) =>
          h('label', { class: 'choice' }, h('input', { type: 'radio', name, value: o.value, checked: k === 0 }), h('span', null, h('strong', null, o.label), o.detail ? h('span', { class: 'small mute' }, o.detail) : null)),
        ),
      ),
    );
    const submit = h('button', { type: 'submit', class: 'btn' }, 'Use this server');
    form.append(err ?? '', submit);
    form.onsubmit = e => {
      e.preventDefault();
      const v = (form.querySelector('input[name=choice]:checked') as HTMLInputElement | null)?.value ?? '';
      void this.send({ choice: v }, submit);
    };
    this.frame(step.title, h('p', null, step.intro), form);
  }

  cancel(back: boolean): void {
    window.clearTimeout(this.timer);
    if (this.flow) void api('DELETE', `/accounts/link/${this.flow}`).catch(() => {});
    this.flow = null;
    if (back) this.done();
  }
}

export function copyRow(label: string, value: string): HTMLElement {
  const b = button('Copy', { class: 'btn secondary' }, icons.copy);
  b.onclick = async () => {
    try {
      await navigator.clipboard.writeText(value);
      toast('Copied');
    } catch {
      const sel = window.getSelection();
      const r = document.createRange();
      r.selectNodeContents(code);
      sel?.removeAllRanges();
      sel?.addRange(r);
      // navigator.clipboard needs a secure origin. The frame serves plain
      // HTTP on the local network, so use the old copy command.
      if (document.execCommand('copy')) toast('Copied');
      else toast('Select the text and copy it', 'error');
    }
  };
  const code = h('code', null, value);
  return h('div', { class: 'copy-row' }, h('span', { class: 'small' }, label), h('div', { class: 'row' }, code, b));
}

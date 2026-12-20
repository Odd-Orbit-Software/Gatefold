// Gatefold web UI: boot, login, shell and routes.

import { api, setUnauthorizedHandler, type AuthStatus } from './api';
import { loginScreen, setupScreen } from './auth';
import { data, loadAll, startLive, stopLive, subscribe } from './data';
import { h, replace, svg } from './dom';
import { icons, mark } from './icons';
import { nowScreen } from './now';
import { photoScreen } from './photo';
import { photosScreen } from './photos';
import { servicesScreen } from './services';
import { settingsScreen } from './settings';
import type { Screen } from './ui';

const root = document.getElementById('app')!;

const TABS = [
  { route: 'now', label: 'Now', icon: icons.now },
  { route: 'photos', label: 'Photos', icon: icons.photos },
  { route: 'services', label: 'Services', icon: icons.services },
  { route: 'settings', label: 'Settings', icon: icons.settings },
] as const;

function parseRoute(): { tab: string; id?: string } {
  const parts = location.hash.replace(/^#\/?/, '').split('/');
  const tab = parts[0] || 'now';
  if ((tab === 'photos' || tab === 'settings') && parts[1]) return { tab, id: parts[1] };
  return { tab: TABS.some(t => t.route === tab) ? tab : 'now' };
}

let screen: Screen | null = null;
let unsubscribe: (() => void) | null = null;

function startShell(): void {
  const tabs = h(
    'nav',
    { class: 'tabs', 'aria-label': 'Gatefold' },
    TABS.map(t => h('a', { class: 'tab', href: `#/${t.route}`, dataset: { route: t.route } }, svg(t.icon), h('span', null, t.label))),
  );
  const connection = h('span', { class: 'connection', role: 'status' });
  const content = h('div', { class: 'content' });
  const shell = h(
    'div',
    { class: 'shell' },
    h('header', { class: 'topbar' }, h('a', { class: 'wordmark', href: '#/now', 'aria-label': 'Gatefold, now on the frame' }, svg(mark), 'Gatefold'), connection, tabs),
    content,
  );
  replace(root, shell);

  function showConnection(): void {
    const down = !data.live;
    if (connection.dataset.down === String(down)) return;
    connection.dataset.down = String(down);
    replace(connection, down ? [h('span', { class: 'mark busy', 'aria-hidden': 'true' }), 'Connecting to the frame'] : []);
  }

  function route(): void {
    const r = parseRoute();
    screen?.destroy?.();
    screen = r.tab === 'photos' && r.id ? photoScreen(r.id) : r.tab === 'photos' ? photosScreen() : r.tab === 'services' ? servicesScreen() : r.tab === 'settings' ? settingsScreen(r.id) : nowScreen();
    for (const a of tabs.querySelectorAll<HTMLAnchorElement>('a')) {
      if (a.dataset.route === r.tab) a.setAttribute('aria-current', 'page');
      else a.removeAttribute('aria-current');
    }
    document.title = screen.title === 'Now' ? 'Gatefold' : `${screen.title} · Gatefold`;
    replace(content, screen.el);
    window.scrollTo(0, 0);
  }

  unsubscribe?.();
  unsubscribe = subscribe(() => {
    showConnection();
    screen?.update?.();
  });
  window.addEventListener('hashchange', route);
  showConnection();
  route();
}

async function boot(): Promise<void> {
  let status: AuthStatus;
  try {
    status = await api<AuthStatus>('GET', '/auth');
  } catch (e) {
    replace(root, h('main', { class: 'auth' }, h('div', { class: 'auth-box' }, h('h1', null, 'Gatefold'), h('p', { class: 'error-text', role: 'alert' }, e instanceof Error ? e.message : String(e)), h('button', { type: 'button', class: 'btn', onclick: () => void boot() }, 'Try again'))));
    return;
  }
  if (!status.password_set) {
    replace(root, setupScreen(status, () => void boot()));
    return;
  }
  if (!status.logged_in) {
    replace(root, loginScreen(() => void boot()));
    return;
  }
  try {
    await loadAll();
  } catch {
    /* the shell shows the connection state */
  }
  startShell();
  startLive();
}

setUnauthorizedHandler(() => {
  stopLive();
  void boot();
});

void boot();

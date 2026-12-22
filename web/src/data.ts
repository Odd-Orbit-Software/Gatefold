// The data the screens show, with live updates from /api/v1/events.

import { api, type Account, type Photo, type Settings, type State } from './api';

export interface Data {
  state: State | null;
  photos: Photo[] | null;
  settings: Settings | null;
  accounts: Account[] | null;
  /** False while the event stream is down. */
  live: boolean;
}

export const data: Data = { state: null, photos: null, settings: null, accounts: null, live: false };

type Listener = () => void;
const listeners = new Set<Listener>();

export function subscribe(f: Listener): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}

function emit(): void {
  for (const f of listeners) f();
}

/** The version of a photo's images: its last processing time. */
export function imageVersion(p: Photo): number {
  return p.prepared;
}

export async function loadAll(): Promise<void> {
  const [state, photos, settings, accounts] = await Promise.all([
    api<State>('GET', '/state'),
    api<Photo[]>('GET', '/photos'),
    api<Settings>('GET', '/settings'),
    api<{ accounts: Account[] }>('GET', '/accounts'),
  ]);
  // After an update, the frame runs a new version with a new web UI.
  if (data.state && data.state.version !== state.version) {
    window.location.reload();
    return;
  }
  Object.assign(data, { state, photos, settings, accounts: accounts.accounts });
  // The pictures of the frame have the shape of the panel.
  const root = document.documentElement.style;
  root.setProperty('--panel-w', String(state.panel.width));
  root.setProperty('--panel-h', String(state.panel.height));
  emit();
}

let reloading: Promise<void> | null = null;
let again = false;

/** Read the state, the photos and the settings again. Calls that come during a
 * read cause one more read after it. */
export function reload(): Promise<void> {
  if (reloading) {
    again = true;
    return reloading;
  }
  reloading = loadAll()
    .catch(() => {})
    .finally(() => {
      reloading = null;
      if (again) {
        again = false;
        void reload();
      }
    });
  return reloading;
}

export function setSettings(s: Settings): void {
  data.settings = s;
  emit();
}

export function updatePhoto(p: Photo): void {
  if (!data.photos) return;
  const i = data.photos.findIndex(x => x.id === p.id);
  if (i >= 0) data.photos[i] = p;
  else data.photos.push(p);
  emit();
}

export function removePhoto(id: string): void {
  if (!data.photos) return;
  data.photos = data.photos.filter(p => p.id !== id);
  emit();
}

let source: EventSource | null = null;

export function startLive(): void {
  stopLive();
  source = new EventSource('/api/v1/events');
  source.addEventListener('change', () => void reload());
  source.onopen = () => {
    data.live = true;
    emit();
  };
  source.onerror = () => {
    data.live = false;
    emit();
  };
}

export function stopLive(): void {
  source?.close();
  source = null;
}

/** A tick each second, for countdowns. */
export function everySecond(f: () => void): () => void {
  const id = window.setInterval(f, 1000);
  return () => window.clearInterval(id);
}

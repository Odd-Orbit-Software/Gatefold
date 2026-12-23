// The Gatefold API (/api/v1). Types follow crates/gatefold/src/server.rs.

export type Orientation = 'landscape' | 'portrait';
export type Speed = 'normal' | 'medium' | 'fast';
export type DitherMode = 'auto' | 'pimoroni' | 'gatefold';
export type Layout = 'tour-bill' | 'centre-label' | 'riso-print' | 'standard' | 'cassette' | 'mixtape' | 'tape-deck';
export type PhotoStatus = 'queued' | 'processing' | 'ready' | 'failed';

export interface AuthStatus {
  password_set: boolean;
  logged_in: boolean;
  min_password: number;
}

export interface RefreshInfo {
  photo: string;
  now_playing: boolean;
  ok: boolean;
  skipped: boolean;
  error: string | null;
  speed: Speed | '';
  seconds: number;
  idle_before: number | null;
}

export type ProviderSlug = 'spotify' | 'subsonic' | 'jellyfin' | 'plex' | 'audiobookshelf' | 'lastfm' | 'listenbrainz';
export type MediaKind = 'track' | 'podcast_episode' | 'audiobook' | 'movie' | 'tv_episode' | 'other';

export interface MediaItem {
  kind: MediaKind;
  id: string;
  title: string;
  subtitle: string | null;
  context: string | null;
  duration_ms: number | null;
}

export type AccountState = 'starting' | 'idle' | 'playing' | 'paused' | 'error' | 'needs_login' | 'off';

export interface Account {
  id: string;
  provider: ProviderSlug;
  provider_name: string;
  label: string;
  enabled: boolean;
  added: number;
  server?: string;
  has_screen: boolean;
  state: AccountState;
  item?: MediaItem;
  progress_ms?: number;
  up_next?: MediaItem[];
  error?: string;
  last_poll?: number;
  polls_last_hour: number;
}

export interface NowPlaying {
  account: string;
  label: string;
  provider: ProviderSlug;
  provider_name: string;
  paused: boolean;
  item: MediaItem;
  progress_ms?: number;
  up_next?: MediaItem[];
}

export interface Field {
  name: string;
  label: string;
  kind: 'text' | 'url' | 'password';
  placeholder?: string;
  help?: string;
  value?: string;
}

export type LinkStep =
  | {
      type: 'form';
      title: string;
      intro: string;
      steps?: string[];
      copy?: { label: string; value: string }[];
      link?: [string, string];
      fields: Field[];
      submit: string;
    }
  | { type: 'show_code'; title: string; intro: string; code: string; url: string; poll_seconds: number }
  | { type: 'choose'; title: string; intro: string; options: { value: string; label: string; detail?: string }[] };

export type StepReply = { result: 'step'; flow: string; step: LinkStep; error?: string } | { result: 'linked'; account: string };

export interface Release {
  version: string;
  /** Markdown, from the changelog. */
  notes: string;
  url: string;
  published: string;
}

export interface UpdateOutcome {
  phase: 'installing' | 'installed' | 'rolled_back' | 'failed';
  from: string;
  to: string;
  at: number;
  message: string | null;
}

export interface UpdateView {
  current: string;
  /** False on a computer, or on a Pi with no update helper. */
  supported: boolean;
  available: Release | null;
  latest: string | null;
  checked_at: number | null;
  error: string | null;
  busy: 'checking' | 'downloading' | 'restarting' | null;
  outcome: UpdateOutcome | null;
}

export interface State {
  version: string;
  update: UpdateView;
  mode: 'photos' | 'now_playing';
  now_playing: NowPlaying | null;
  accounts: number;
  panel: {
    profile: string;
    name: string;
    width: number;
    height: number;
    /** The number of inks: 6 or 7. */
    colours: number;
    /** A small panel, 7.3" and smaller. It has fewer layouts. */
    small: boolean;
    /** The music layouts that the panel has. It shows Standard for the others. */
    music_layouts: Layout[];
    /** The same for films and TV episodes, for audiobooks and for podcasts. */
    video_layouts: VideoLayout[];
    audiobook_layouts: AudiobookLayout[];
    podcast_layouts: PodcastLayout[];
    /** One entry for each speed that the panel has. */
    refresh_times: { speed: Speed; cold: number; warm: number }[];
  };
  orientation: Orientation;
  current_photo: string | null;
  showing_now_playing: boolean;
  shown_at: number | null;
  refreshing: { photo: string; now_playing: boolean; started_ms: number; expected_seconds: number; speed: Speed } | null;
  next_photo_at: number | null;
  last_refresh: RefreshInfo | null;
  /** Quiet hours now: off, photos (the slideshow stops) or all (no refreshes). */
  quiet: 'off' | 'photos' | 'all';
  /** Unix seconds: a button changed quiet hours until this time. */
  quiet_until: number | null;
  /** Unix seconds: a button stopped now playing until this time. */
  photos_until: number | null;
  /** Unix seconds: the address screen shows until this time. */
  address_until: number | null;
  last_button: { button: string; action: ButtonAction; at: number; done: boolean; closed_address: boolean; pending: boolean; note: string | null } | null;
  current: { id: string; number: number; name: string } | null;
  photos: { total: number; ready: number; queued: number; failed: number };
}

export interface Photo {
  id: string;
  number: number;
  name: string;
  added: number;
  enabled: boolean;
  focus: { landscape: [number, number]; portrait: [number, number] };
  status: PhotoStatus;
  error?: string;
  dither: DitherMode | null;
  colourfulness: number | null;
  dither_used: DitherMode | null;
  prepared: number;
  thumb: string | null;
}

export interface Settings {
  orientation: Orientation;
  slideshow: {
    interval_minutes: number;
    order: 'shuffle' | 'upload';
    fit: 'fill' | 'fit';
    border: [number, number, number];
  };
  refresh: { photos: Speed; now_playing: Speed; spoken: Speed; video: Speed };
  layout: Layout;
  dither: DitherMode;
  now_playing: { anticipate: boolean; audiobook: AudiobookLayout; podcast: PodcastLayout; video: VideoLayout; tv: VideoLayout; album_mode: boolean; series_mode: boolean };
  quiet: { enabled: boolean; start: string; end: string; now_playing: boolean; time_zone: string };
  buttons: Record<ButtonLetter, ButtonAction>;
}

export type ButtonLetter = 'a' | 'b' | 'c' | 'd';
export type ButtonAction = 'none' | 'play_pause' | 'next' | 'previous' | 'refresh' | 'quiet_start' | 'quiet_stop' | 'show_photos' | 'next_layout' | 'orientation' | 'show_address';

export type AudiobookLayout = 'listing' | 'shelf' | 'library' | 'paperback' | 'open-book' | 'standard' | 'riso-print';
export type PodcastLayout = 'ticket' | 'listing' | 'on-air' | 'archive-tape' | 'standard' | 'riso-print';
export type VideoLayout = 'tube' | 'one-sheet' | 'rental' | 'standard' | 'riso-print';

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** Called when the server says the session ended. */
export let onUnauthorized: () => void = () => {};
export function setUnauthorizedHandler(f: () => void): void {
  onUnauthorized = f;
}

export async function api<T = void>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api/v1${path}`, {
      method,
      headers: body === undefined ? {} : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: 'same-origin',
    });
  } catch {
    throw new ApiError(0, 'Gatefold does not answer. Check that the frame is on and on your network.');
  }
  if (res.status === 401 && !path.startsWith('/auth/')) {
    onUnauthorized();
  }
  if (!res.ok) {
    let message = `The request failed (${res.status}).`;
    try {
      const j = (await res.json()) as { error?: string };
      if (j.error) message = sentence(j.error);
    } catch {
      /* not JSON */
    }
    throw new ApiError(res.status, message);
  }
  if (res.status === 204 || res.status === 202) return undefined as T;
  const text = await res.text();
  return (text ? JSON.parse(text) : undefined) as T;
}

/** The server writes messages in lower case without a full stop. */
export function sentence(s: string): string {
  const t = s.trim();
  if (!t) return t;
  const first = t.charAt(0).toUpperCase() + t.slice(1);
  return /[.!?]$/.test(first) ? first : `${first}.`;
}

export interface UploadProgress {
  loaded: number;
  total: number;
}

/** A photo in the answer to an upload. `duplicate`: the file was already in
 * the crate, and the upload added nothing. */
export type UploadedPhoto = Photo & { duplicate: boolean };

/** Upload files with progress. Resolves with one photo for each file.
 *
 * Each file goes in its own request, one after the other. A request with
 * many photos is large and slow. If it stops, some browsers send all of it
 * again. */
export async function upload(files: File[], progress: (p: UploadProgress) => void): Promise<UploadedPhoto[]> {
  const total = files.reduce((n, f) => n + f.size, 0);
  const photos: UploadedPhoto[] = [];
  let done = 0;
  for (const f of files) {
    // The browser counts the bytes of the request, which has more than the file.
    photos.push(...(await uploadOne(f, loaded => progress({ loaded: done + Math.min(loaded, f.size), total }))));
    done += f.size;
    progress({ loaded: done, total });
  }
  return photos;
}

function uploadOne(file: File, progress: (loaded: number) => void): Promise<UploadedPhoto[]> {
  return new Promise((resolve, reject) => {
    const form = new FormData();
    form.append('file', file, file.name);
    const xhr = new XMLHttpRequest();
    xhr.open('POST', '/api/v1/photos');
    xhr.responseType = 'json';
    xhr.upload.onprogress = e => progress(e.loaded);
    xhr.onload = () => {
      if (xhr.status === 401) onUnauthorized();
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(xhr.response as UploadedPhoto[]);
      } else {
        const msg = (xhr.response as { error?: string } | null)?.error;
        reject(new ApiError(xhr.status, msg ? sentence(msg) : `The upload failed (${xhr.status}).`));
      }
    };
    xhr.onerror = () => reject(new ApiError(0, 'The upload stopped. Check the connection to the frame.'));
    xhr.send(form);
  });
}

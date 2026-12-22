import type { DitherMode, Speed } from './api';
import { data } from './data';

export const catNo = (n: number): string => `GF-${String(n).padStart(4, '0')}`;

/** The refresh speeds as record speeds. 33⅓ is the slowest and best. */
export const SPEEDS: { speed: Speed; rpm: string; what: string; period: number }[] = [
  { speed: 'normal', rpm: '33⅓', what: 'Best colour', period: 60 / (100 / 3) },
  { speed: 'medium', rpm: '45', what: 'Balanced', period: 60 / 45 },
  { speed: 'fast', rpm: '78', what: 'Fastest', period: 60 / 78 },
];

/** The speeds that the panel has. A panel with one speed has no choice. */
export const panelSpeeds = () => {
  const times = data.state?.panel.refresh_times ?? [];
  return SPEEDS.filter(s => times.some(t => t.speed === s.speed));
};

/** The number of inks of the panel, as a word. */
export const inkCount = () => (data.state?.panel.colours === 7 ? 'seven' : 'six');

export const speedInfo = (s: Speed | '') => SPEEDS.find(x => x.speed === s) ?? SPEEDS[0]!;

export const DITHER: Record<DitherMode, { name: string; what: string }> = {
  auto: {
    name: 'Auto',
    what: 'Gatefold measures each photo. Colourful photos get Pimoroni, muted photos get Gatefold.',
  },
  pimoroni: {
    name: 'Pimoroni',
    what: 'Warm, deep colour. Best for bright and colourful photos.',
  },
  gatefold: {
    name: 'Gatefold',
    what: 'More detail in dark areas. Best for muted and dark photos.',
  },
};

export function secondsText(s: number): string {
  return `${s < 10 ? s.toFixed(1) : Math.round(s)} s`;
}

/** "in 12 min", "in 1 h 5 min", "in less than a minute". */
export function untilText(unixSeconds: number, now = Date.now() / 1000): string {
  const d = Math.max(0, Math.round(unixSeconds - now));
  if (d < 60) return 'in less than a minute';
  const m = Math.round(d / 60);
  if (m < 60) return `in ${m} min`;
  const hours = Math.floor(m / 60);
  const rest = m % 60;
  return rest ? `in ${hours} h ${rest} min` : `in ${hours} h`;
}

/** "just now", "4 min ago", "2 h ago", "3 days ago". */
export function agoText(unixSeconds: number, now = Date.now() / 1000): string {
  const d = Math.max(0, now - unixSeconds);
  if (d < 60) return 'just now';
  const m = Math.floor(d / 60);
  if (m < 60) return `${m} min ago`;
  const hours = Math.floor(m / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? 'yesterday' : `${days} days ago`;
}

export function clockText(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function intervalText(minutes: number): string {
  if (minutes < 60) return `${minutes} minutes`;
  const h = minutes / 60;
  if (Number.isInteger(h)) return h === 1 ? '1 hour' : `${h} hours`;
  return `${minutes} minutes`;
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

// One icon set: 24 × 24, 1.75 stroke, round joins. Drawn for Gatefold.

const s = (body: string, sw = 1.75) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;

export const icons = {
  // A picture frame on a wall hook.
  now: s('<path d="M9 5.5 12 3l3 2.5"/><rect x="3" y="5.5" width="18" height="14.5" rx="0.5"/><rect x="6" y="8.5" width="12" height="8.5"/>'),
  // Prints in a stack.
  photos: s('<rect x="6.5" y="3" width="14.5" height="11.5"/><path d="M3 7v13.5h14.5"/><path d="m9 12 3-3 3 2.5 3-3"/>'),
  // Three record spines in a crate.
  services: s('<path d="M3 9v11.5h18V9"/><path d="M6.5 18.5V5M10.5 18.5V3.5M14.5 18.5V6"/><path d="M17.5 18.5 19.5 7"/>'),
  // Two faders.
  settings: s('<path d="M7 3v18M17 3v18"/><rect x="4.5" y="13" width="5" height="3.5" fill="currentColor"/><rect x="14.5" y="6" width="5" height="3.5" fill="currentColor"/>'),
  back: s('<path d="M15 5 8 12l7 7"/>'),
  next: s('<path d="M5 5.5v13l9-6.5-9-6.5Z"/><path d="M18 5.5v13"/>'),
  plus: s('<path d="M12 5v14M5 12h14"/>', 2),
  check: s('<path d="m5 12.5 4.5 4.5L19 7.5"/>', 2.25),
  trash: s('<path d="M4 7h16M9.5 7V4h5v3M6.5 7l1 13h9l1-13"/>'),
  landscape: s('<rect x="3" y="6" width="18" height="12.5"/>'),
  portrait: s('<rect x="6" y="3" width="12.5" height="18"/>'),
  focus: '<svg viewBox="0 0 28 28" fill="none"><circle cx="14" cy="14" r="9" stroke="#fff" stroke-width="4"/><circle cx="14" cy="14" r="9" stroke="#141414" stroke-width="2"/><circle cx="14" cy="14" r="2" fill="#141414" stroke="#fff" stroke-width="1"/></svg>',
  grip: s('<path d="M5 9h14M5 15h14"/>'),
  up: s('<path d="m6 15 6-6 6 6"/>'),
  down: s('<path d="m6 9 6 6 6-6"/>'),
  copy: s('<rect x="8" y="8" width="12" height="12"/><path d="M16 8V4H4v12h4"/>'),
  open: s('<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v6H4V6h6"/>'),
  close: s('<path d="M6 6l12 12M18 6 6 18"/>'),
  logout: s('<path d="M14 4H5v16h9"/><path d="m17 8 4 4-4 4M21 12H10"/>'),
};

/** The Gatefold mark: a record half out of its sleeve. */
export const mark = `<svg viewBox="0 0 32 32"><circle cx="20.5" cy="16" r="10.5" fill="#141414"/><circle cx="20.5" cy="16" r="3.6" fill="#c3312d"/><circle cx="20.5" cy="16" r="0.9" fill="#fff"/><rect x="2.5" y="4.5" width="17" height="23" fill="#fff" stroke="#141414" stroke-width="2"/></svg>`;

/** A turning record for refresh progress. */
export const disc = `<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#141414"/><circle cx="12" cy="12" r="8" fill="none" stroke="#fff" stroke-opacity="0.25" stroke-width="0.75"/><circle cx="12" cy="12" r="5.5" fill="none" stroke="#fff" stroke-opacity="0.25" stroke-width="0.75"/><path d="M12 1a11 11 0 0 1 11 11" stroke="#fff" stroke-opacity="0.45" stroke-width="1"/><circle cx="12" cy="12" r="3.4" fill="#e6c02a"/><circle cx="12" cy="12" r="0.9" fill="#fff"/></svg>`;

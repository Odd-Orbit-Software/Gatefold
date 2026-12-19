// Shared UI parts: toast, screen type, busy buttons.

import { h, svg, type Child } from './dom';

export interface Screen {
  el: HTMLElement;
  /** The data changed. */
  update?(): void;
  destroy?(): void;
  title: string;
}

let toastEl: HTMLElement | null = null;
let toastTimer = 0;

export function toast(message: string, kind: 'ok' | 'error' = 'ok'): void {
  toastEl?.remove();
  window.clearTimeout(toastTimer);
  toastEl = h('div', { class: `toast ${kind === 'error' ? 'error' : ''}`, role: kind === 'error' ? 'alert' : 'status' }, message);
  document.body.appendChild(toastEl);
  toastTimer = window.setTimeout(() => toastEl?.remove(), kind === 'error' ? 6000 : 2600);
}

/** Run `work` with the button in its busy state. */
export async function busy<T>(btn: HTMLButtonElement, label: string, work: () => Promise<T>): Promise<T | undefined> {
  const old = Array.from(btn.childNodes);
  btn.disabled = true;
  btn.classList.add('busy');
  btn.setAttribute('aria-busy', 'true');
  btn.replaceChildren(label);
  try {
    return await work();
  } catch (e) {
    toast(e instanceof Error ? e.message : String(e), 'error');
    return undefined;
  } finally {
    btn.disabled = false;
    btn.classList.remove('busy');
    btn.removeAttribute('aria-busy');
    btn.replaceChildren(...old);
  }
}

export function button(label: Child, attrs: Record<string, unknown> = {}, icon?: string): HTMLButtonElement {
  return h('button', { type: 'button', class: 'btn', ...attrs }, icon ? svg(icon) : null, label);
}

export function mark(kind: 'ok' | 'busy' | 'error' | 'off' | '', label?: string): HTMLElement {
  return h('span', { class: `mark ${kind}`, role: label ? 'img' : undefined, 'aria-label': label, 'aria-hidden': label ? undefined : 'true' });
}

/** A radio group drawn as a segmented control. */
export function segmented<T extends string>(
  name: string,
  legend: string,
  options: { value: T; label: Child; title?: string }[],
  value: T,
  onChange: (v: T) => void,
  cls = '',
): HTMLElement {
  return h(
    'div',
    { class: `segmented ${cls}`, role: 'radiogroup', 'aria-label': legend },
    options.map(o =>
      h(
        'label',
        { title: o.title },
        h('input', {
          type: 'radio',
          name,
          value: o.value,
          checked: o.value === value,
          onchange: () => onChange(o.value),
        }),
        o.label,
      ),
    ),
  );
}

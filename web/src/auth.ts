// First-run password setup and login.

import { api, type AuthStatus } from './api';
import { h, svg } from './dom';
import { mark } from './icons';

function shell(...children: Node[]): HTMLElement {
  return h('main', { class: 'auth' }, h('div', { class: 'auth-box' }, h('span', { class: 'wordmark' }, svg(mark), 'Gatefold'), ...children));
}

function errorLine(): HTMLElement {
  return h('p', { class: 'error-text', role: 'alert', hidden: true });
}

function showError(el: HTMLElement, message: string): void {
  el.textContent = message;
  el.hidden = false;
}

export function setupScreen(status: AuthStatus, done: () => void): HTMLElement {
  const code = h('input', {
    id: 'setup-code',
    type: 'text',
    inputMode: 'numeric',
    autocomplete: 'one-time-code',
    pattern: '[0-9]{6}',
    maxLength: 6,
    required: true,
  });
  const pw = h('input', { id: 'setup-pw', type: 'password', autocomplete: 'new-password', minLength: status.min_password, required: true });
  const pw2 = h('input', { id: 'setup-pw2', type: 'password', autocomplete: 'new-password', required: true });
  const err = errorLine();
  const submit = h('button', { type: 'submit', class: 'btn wide' }, 'Set the password');
  const form = h(
    'form',
    {
      onsubmit: async (e: Event) => {
        e.preventDefault();
        err.hidden = true;
        if (pw.value !== pw2.value) {
          pw2.setAttribute('aria-invalid', 'true');
          showError(err, 'The two passwords are not the same.');
          return;
        }
        pw2.removeAttribute('aria-invalid');
        submit.disabled = true;
        submit.textContent = 'Setting the password';
        try {
          await api('POST', '/auth/setup', { code: code.value.trim(), password: pw.value });
          done();
        } catch (e) {
          showError(err, e instanceof Error ? e.message : String(e));
          submit.disabled = false;
          submit.textContent = 'Set the password';
        }
      },
    },
    h(
      'div',
      { class: 'field' },
      h('label', { for: 'setup-code' }, 'Setup code'),
      code,
      h('div', { class: 'help' }, 'Six digits from the Gatefold log. On the Pi, run:', h('pre', null, 'journalctl -u gatefold | grep "setup code"')),
    ),
    h(
      'div',
      { class: 'field' },
      h('label', { for: 'setup-pw' }, 'Password'),
      pw,
      h('p', { class: 'help' }, `${status.min_password} or more characters.`),
    ),
    h('div', { class: 'field' }, h('label', { for: 'setup-pw2' }, 'Password again'), pw2),
    err,
    submit,
  );
  return shell(
    h('div', null, h('h1', null, 'Set up the frame'), h('p', { class: 'mute lead' }, 'Set the password for this frame. Everybody who uses the web UI needs it.')),
    form,
  );
}

export function loginScreen(done: () => void): HTMLElement {
  const pw = h('input', { id: 'login-pw', type: 'password', autocomplete: 'current-password', required: true, autofocus: true });
  const err = errorLine();
  const submit = h('button', { type: 'submit', class: 'btn wide' }, 'Log in');
  const form = h(
    'form',
    {
      onsubmit: async (e: Event) => {
        e.preventDefault();
        err.hidden = true;
        submit.disabled = true;
        submit.textContent = 'Checking';
        try {
          await api('POST', '/auth/login', { password: pw.value });
          done();
        } catch (e) {
          pw.setAttribute('aria-invalid', 'true');
          showError(err, e instanceof Error ? e.message : String(e));
          pw.select();
          submit.disabled = false;
          submit.textContent = 'Log in';
        }
      },
    },
    h('div', { class: 'field' }, h('label', { for: 'login-pw' }, 'Password'), pw),
    err,
    submit,
  );
  return shell(h('h1', null, 'Log in'), form);
}

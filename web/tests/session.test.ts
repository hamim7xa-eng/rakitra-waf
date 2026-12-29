// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { router } from '../src/lib/router.svelte';
import { serve } from './server';
import { audience, statistics } from './statistics-fixtures';

beforeAll(() => {
  // jsdom does not have these.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event('close'));
  };
  vi.stubGlobal(
    'EventSource',
    class {
      close() {}
    },
  );
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  router.go('/');
});

const refused = { status: 401, body: { error: 'sign in first' } };
const type = async (label: string, value: string) =>
  fireEvent.input(await screen.findByLabelText(label), { target: { value } });
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));

test('logs in with a password and a code, and returns to the page', async () => {
  let loggedIn = false;
  let ended = false;
  const viewer = { name: 'v@shop.test', role: 'viewer', scopes: ['apps:read'], apps: [], recovery_codes: 9 };
  const sent = serve({
    'GET /auth/me': () => (loggedIn ? { body: viewer } : refused),
    'GET /auth/setup': { body: { needed: false } },
    'POST /auth/login': { body: { ticket: 'abc' } },
    'POST /auth/verify': (body) => {
      if ((body as { code: string }).code !== '123456') {
        return { status: 401, body: { error: 'wrong or already used code' } };
      }
      loggedIn = true;
      return { body: { message: '' } };
    },
    'GET /apps': () => (ended ? refused : { body: [] }),
  });
  router.go('/apps');
  render(App);
  await type('Work email', 'v@shop.test');
  await type('Password', 'horse battery staple');
  await press('Sign in');
  await type('6-digit code', '000000');
  await press('Verify');
  expect((await screen.findByRole('alert')).textContent).toContain('Wrong or already');
  await type('6-digit code', '123456');
  await press('Verify');
  expect(await screen.findByText(/Protect your first application/)).toBeTruthy();
  expect(sent).toContainEqual({
    method: 'POST',
    path: '/auth/verify',
    body: { ticket: 'abc', code: '123456' },
  });

  // A viewer does not see what only administrators may do.
  expect(screen.queryByRole('link', { name: 'Server' })).toBeNull();
  await fireEvent.click(screen.getAllByRole('link', { name: 'Settings' })[0]!);
  expect(await screen.findByRole('link', { name: 'My account' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Users' })).toBeNull();
  router.go('/settings/users');
  expect(await screen.findByText(/does not have access/)).toBeTruthy();

  ended = true;
  router.go('/apps');
  expect(await screen.findByText('Your session expired. Sign in again.')).toBeTruthy();
});

test('creates the first account', async () => {
  let created = false;
  serve({
    'GET /auth/me': () =>
      created
        ? { body: { name: 'a@shop.test', role: 'admin', scopes: [], apps: [], recovery_codes: 1 } }
        : refused,
    'GET /auth/setup': { body: { needed: true } },
    'POST /auth/invitation': { body: { email: null, name: null, role: 'admin', expires: 1 } },
    'POST /auth/enroll': { body: { secret: 'SECRETKEY', uri: '', qr: ['10', '01'] } },
    'POST /auth/confirm': () => {
      created = true;
      return { body: { email: 'a@shop.test', recovery_codes: ['aaaa-bbbb'] } };
    },
    'GET /health': { body: { status: 'ok', version: '1', uptime_seconds: 1, apps: 0 } },
    'GET /false-positives': { body: [] },
    'GET /readiness': { body: [] },
    'GET /apps': { body: [] },
    'GET /statistics': { body: statistics },
    'GET /statistics/audience': { body: audience },
    'POST /events/search': { body: [] },
  });
  render(App);
  await type('Setup token', 'token');
  await press('Continue');
  await type('Name', 'Ana');
  await type('Email', 'a@shop.test');
  await type('Password', 'horse battery staple');
  await type('Repeat password', 'horse battery stapler');
  await press('Continue');
  expect((await screen.findByRole('alert')).textContent).toContain('do not match');
  await type('Repeat password', 'horse battery staple');
  await press('Continue');
  expect(await screen.findByText('SECRETKEY')).toBeTruthy();
  // A mistake in the email can still be corrected.
  await press('Back');
  expect((await screen.findByLabelText<HTMLInputElement>('Email')).value).toBe('a@shop.test');
  await type('Password', 'horse battery staple');
  await type('Repeat password', 'horse battery staple');
  await press('Continue');
  await type('6-digit code', '123456');
  await press('Create account');
  expect(await screen.findByText('aaaa-bbbb')).toBeTruthy();
  // The codes are not shown again, so they have to be saved first.
  const open: HTMLButtonElement = screen.getByRole('button', { name: 'Open the panel' });
  expect(open.disabled).toBe(true);
  await fireEvent.click(screen.getByLabelText('I have saved them'));
  await press('Open the panel');
  expect(await screen.findByText('No applications are protected yet.')).toBeTruthy();
});

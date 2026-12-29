// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { group } from '../src/lib/doctor';
import { router } from '../src/lib/router.svelte';
import { serve } from './server';

beforeAll(() => {
  // jsdom does not have these.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event('close'));
  };
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  router.go('/');
});

const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const me = {
  body: { name: 'a', role: 'admin', scopes: ['doctor:read', 'config:read'], apps: [], recovery_codes: 9 },
};
const https = {
  level: 'medium',
  title: 'No HTTPS',
  evidence: 'This application has no tls section',
  impact: 'Passwords and cookies can be read on the network.',
  fix: 'Add tls with acme: true',
};
const fine = { level: 'ok', title: 'Mode', evidence: 'Attacks are blocked', impact: '', fix: '' };

test('the same problem in two applications is shown once', () => {
  const found = group([
    { ...https, app: 'shop' },
    { ...https, app: 'blog' },
    { ...https, title: 'Something new', app: null },
  ]);
  expect(found.map(({ title, places }) => [title, places.length])).toEqual([
    ['The connection is not encrypted', 2],
    ['Something new', 1],
  ]);
  // What this panel does not know keeps the words of the server.
  expect(found[1]?.fix).toBe('Add tls with acme: true');
});

test('the security check leads to the setting', async () => {
  serve({
    'GET /auth/me': me,
    'GET /doctor': { body: [{ ...https, app: 'shop' }, { ...fine, app: 'shop' }] },
  });
  router.go('/server');
  render(App);
  expect(await screen.findByText('1 thing to improve')).toBeTruthy();
  expect(screen.getByText('Already fine (1)')).toBeTruthy();
  const link = screen.getByRole('link', { name: 'Open HTTPS of shop' });
  expect(link.getAttribute('href')).toBe('/apps/shop/tls');
});

test('a server without others says that this is enough', async () => {
  serve({ 'GET /auth/me': me, 'GET /cluster': { body: { role: null, nodes: [] } } });
  router.go('/server/cluster');
  render(App);
  expect(await screen.findByText('This server works on its own')).toBeTruthy();
});

test('servers that are behind are counted', async () => {
  const node = { name: 'web1', seen: Date.now(), current: true, problem: '', version: '1' };
  const nodes = [node, { ...node, name: 'web2', current: false }, { ...node, name: 'web3', seen: null, current: false }];
  serve({
    'GET /auth/me': me,
    'GET /cluster': { body: { role: 'controller', revision: 'abc', problem: '', nodes } },
  });
  router.go('/server/cluster');
  render(App);
  expect(await screen.findByText('2 of 3 servers need attention')).toBeTruthy();
  expect(screen.getByText('Uses older settings')).toBeTruthy();
  expect(screen.getByText('Not connected yet')).toBeTruthy();
  await press('Copy');
});

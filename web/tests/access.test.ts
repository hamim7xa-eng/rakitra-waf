// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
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

const me = (scopes: string[]) => ({
  body: { name: 'a', role: 'admin', scopes, apps: [], recovery_codes: 9 },
});
const apps = [{ name: 'shop', domains: ['shop.test'], mode: 'block', upstreams: [] }];
const change = async (label: string, value: string) =>
  fireEvent.input(await screen.findByLabelText(label), { target: { value } });
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const entry = {
  id: 7,
  app: 'shop',
  kind: 'ip',
  list: 'deny',
  value: '203.0.113.7',
  reason: 'scanning',
  owner: 'Ana',
  created: 1,
  expires: null,
  used: 3,
};
const fixed = { ...entry, id: null, value: '198.51.100.0/24', reason: '', owner: '', created: null };
const overview = { body: { entries: [entry, fixed], databases: [] } };
const scopes = ['apps:read', 'access:read', 'access:write'];

test('an address is only refused after its effect was shown', async () => {
  const sent = serve({
    'GET /auth/me': me(scopes),
    'GET /apps': { body: apps },
    'GET /access': overview,
    'POST /access': { body: { entries: [entry], impact: null, warnings: ['This is your address'] } },
  });
  router.go('/protection/access');
  render(App);
  await press('Add IPs');
  await change('IP addresses or ranges', '203.0.113.7\n203.0.113.8');
  await change('Reason', 'scanning');
  await press('See the effect');
  expect(await screen.findByText('This is your address.')).toBeTruthy();
  await press('Use it now');
  expect(await screen.findByText(/Added to the list: 1\./)).toBeTruthy();
  const bodies = sent.filter(({ method }) => method === 'POST').map(({ body }) => body);
  const wanted = {
    app: null,
    kind: 'ip',
    list: 'deny',
    values: ['203.0.113.7', '203.0.113.8'],
    csv: null,
    reason: 'scanning',
    expires_hours: 168,
    own_address: null,
  };
  expect(bodies).toEqual([
    { ...wanted, dry_run: true },
    { ...wanted, dry_run: false },
  ]);
});

test('entries of the file cannot be removed here', async () => {
  const sent = serve({
    'GET /auth/me': me(scopes),
    'GET /apps': { body: apps },
    'GET /access': overview,
    'POST /access/remove': { body: { entries: [entry], impact: null, warnings: [] } },
  });
  router.go('/protection/access');
  render(App);
  expect(await screen.findByText(/Written in the configuration file/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Remove 198.51.100.0/24' })).toBeNull();
  await press('Remove 203.0.113.7');
  await press('Remove');
  expect(await screen.findByText('Removed from the list: 1.')).toBeTruthy();
  const bodies = sent.filter(({ method }) => method === 'POST').map(({ body }) => body);
  expect(bodies).toEqual([
    { ids: [7], own_address: null, dry_run: true },
    { ids: [7], own_address: null, dry_run: false },
  ]);
});

test('a country is refused from its attacks, after the effect was shown', async () => {
  const plan = {
    entries: [{ ...entry, app: null, kind: 'country', value: 'SG' }],
    impact: { examined: 100, newly_blocked: 12, newly_allowed: 0, newly_flagged: 0 },
    warnings: [],
  };
  const sent = serve({
    'GET /auth/me': me([...scopes, 'events:read']),
    'GET /apps': { body: apps },
    'GET /alerts': { body: [] },
    'POST /events/search': { body: [] },
    'POST /access': { body: plan },
  });
  router.go('/activity#country=SG&action=blocked&hours=24');
  render(App);
  const chosen = await screen.findByLabelText<HTMLSelectElement>('Country');
  expect(chosen.value).toBe('SG');
  expect(sent.find(({ path }) => path === '/events/search')?.body).toMatchObject({
    country: 'SG',
    action: 'blocked',
  });
  await press('Block this country');
  await press('See the effect');
  expect(await screen.findByText(/12 more/)).toBeTruthy();
  await press('Use it now');
  expect(await screen.findByText(/Added to the list: 1\./)).toBeTruthy();
  expect(sent.at(-1)?.body).toMatchObject({
    app: null,
    kind: 'country',
    list: 'deny',
    values: ['SG'],
    reason: 'Attacks from Singapore',
    dry_run: false,
  });
});

test('it is told when only some countries get in', async () => {
  const only = { ...entry, kind: 'country', list: 'only', value: 'ID' };
  const databases = [{ kind: 'country', name: 'Test', built: Date.now() }];
  serve({
    'GET /auth/me': me(scopes),
    'GET /apps': { body: apps },
    'GET /access': { body: { entries: [only, { ...only, id: 8, value: 'SG' }], databases } },
  });
  router.go('/protection/access');
  render(App);
  await fireEvent.click(await screen.findByLabelText('Countries (2)'));
  expect(
    await screen.findByText('Only visitors from Indonesia or Singapore can open shop.'),
  ).toBeTruthy();
});

test('countries need a database first', async () => {
  serve({ 'GET /auth/me': me(scopes), 'GET /apps': { body: apps }, 'GET /access': overview });
  router.go('/protection/access');
  render(App);
  await fireEvent.click(await screen.findByLabelText('Countries'));
  expect(await screen.findByText(/First install the database/)).toBeTruthy();
  const add: HTMLButtonElement = screen.getByRole('button', { name: 'Add countries' });
  expect(add.disabled).toBe(true);
  // Only an admin can install one.
  expect(screen.queryByLabelText('Upload Country database')).toBeNull();
});

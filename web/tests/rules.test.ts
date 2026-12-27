// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { router } from '../src/lib/router.svelte';
import { nextId, toCondition, toRows, type Condition } from '../src/lib/rules';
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
  body: { name: 'a', role: 'admin', scopes, recovery_codes: 9 },
});
const apps = [{ name: 'shop', domains: ['shop.test'], mode: 'block', upstreams: [] }];
const change = async (label: string, value: string) =>
  fireEvent.input(await screen.findByLabelText(label), { target: { value } });
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const everything = ['apps:read', 'rules:read', 'config:read', 'config:write', 'replay'];
const plan = { applied: false, version: null, diff: '-a\n+b\n', loosened: [], warnings: [] };
const summary = {
  id: 'cust-004',
  name: 'Old',
  detector: null,
  mode: 'block',
  action: 'score',
  score: 5,
  apps: [],
  note: null,
  expires: null,
  ended: false,
  hits: 3,
};

test('conditions survive the visual editor', () => {
  const conditions: Condition[] = [
    { field: 'path', starts_with: '/a' },
    { field: 'header:X-Api: 1', exists: false },
    {
      all: [
        { field: 'param:id', regex: '^\\d+$', ignore_case: true },
        { not: { field: 'country', in: ['ID', 'SG'] } },
      ],
    },
    { any: [{ field: 'asn', equals: '1' }, { field: 'param:n', greater_than: 1.5 }] },
  ];
  for (const condition of conditions) {
    const rows = toRows(condition);
    expect(rows && toCondition(rows)).toEqual(condition);
  }
});

test('the visual editor refuses what it cannot show', () => {
  const leaf = { field: 'path', equals: '/a' };
  expect(toRows({ any: [{ all: [leaf, leaf] }, leaf] })).toBeUndefined();
  expect(toRows({ not: { any: [leaf, leaf] } })).toBeUndefined();
  expect(toRows({ field: 'args', in: ['a,b'] })).toBeUndefined();
});

test('new ids follow the highest one', () => {
  expect(nextId('cust', ['cust-002', 'cust-010', 'vp-099', 'cust-x'])).toBe('cust-011');
  expect(nextId('vp', [])).toBe('vp-001');
});

test('a new rule starts by only recording, and is tried as if it blocked', async () => {
  const sent = serve({
    'GET /auth/me': me(everything),
    'GET /apps': { body: apps },
    'GET /rules': { body: [summary] },
    'POST /rules': { body: plan },
    'POST /replay': {
      body: {
        examined: 10,
        newly_blocked: 2,
        newly_allowed: 0,
        newly_flagged: 0,
        allowed_attacks: 0,
        samples: [],
        rules: [],
      },
    },
  });
  router.go('/protection/rules/_new');
  render(App);
  await change('Name', 'Report');
  await change('Value', '/report');
  await press('Enable in Detect mode');
  await press('Preview impact');
  expect(await screen.findByText(/as if this rule were already blocking/)).toBeTruthy();
  const [made, tried] = sent.filter(({ method }) => method === 'POST').map(({ body }) => body);
  expect(made).toMatchObject({
    settings: {
      id: 'cust-005',
      name: 'Report',
      mode: 'detect',
      when: { field: 'path', starts_with: '/report' },
    },
    dry_run: true,
  });
  expect(tried).toMatchObject({ rule: { id: 'cust-005', mode: 'block' }, app: null });
});

test('people who may not change rules only see them', async () => {
  serve({ 'GET /auth/me': me(['rules:read']), 'GET /rules': { body: [summary] } });
  router.go('/protection');
  render(App);
  expect(await screen.findByText('Old')).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Old' })).toBeNull();
  expect(screen.queryByRole('button', { name: '+ Rule' })).toBeNull();
  expect(screen.queryByLabelText('Mode cust-004')).toBeNull();
});

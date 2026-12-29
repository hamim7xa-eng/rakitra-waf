// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { router } from '../src/lib/router.svelte';
import { conditionText, nextId, ruleExamples, toCondition, toRows, type Condition } from '../src/lib/rules';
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
  await press('Start recording');
  await press('Preview impact');
  expect(await screen.findByText(/as if the rule already blocked/)).toBeTruthy();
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

test('a rule is told in words', () => {
  const office = { not: { field: 'ip', in: ['10.0.0.0/8'] } };
  expect(conditionText({ all: [{ field: 'path', starts_with: '/admin' }, office] })).toBe(
    'the page address starts with “/admin”, and the IP of the visitor is not one of “10.0.0.0/8”',
  );
  expect(conditionText({ field: 'header:x-a', exists: false })).toBe(
    'the “x-a” header does not exist',
  );
  // Not complete, or too complex.
  expect(conditionText({ field: 'path', equals: '' })).toBeUndefined();
  expect(conditionText({ not: { any: [office, office] } })).toBeUndefined();
  for (const { when } of ruleExamples) expect(conditionText(when)).toBeTruthy();
});

test('a known hole is closed from an example', async () => {
  const sent = serve({
    'GET /auth/me': me(everything),
    'GET /apps': { body: apps },
    'GET /rules': { body: [summary] },
    'POST /rules': { body: plan },
  });
  router.go('/protection/rules/_patch');
  render(App);
  await press('Allow only letters in one parameter');
  await change('CVE, ticket, or reason', 'CVE-2026-0001');
  await press('Start recording');
  await screen.findByText('Add this rule');
  expect(sent.at(-1)?.body).toMatchObject({
    settings: { id: 'vp-001', mode: 'detect', action: 'block', note: 'CVE-2026-0001' },
  });
});

test('rules show which of them may have made mistakes', async () => {
  serve({
    'GET /auth/me': me([...everything, 'events:read']),
    'GET /alerts': { body: [] },
    'GET /rules': { body: [summary, { ...summary, id: 'xss-001', name: 'XSS', detector: 'xss' }] },
    'GET /false-positives': { body: [{ rule: 'xss-001' }, { rule: 'xss-001' }] },
  });
  router.go('/protection');
  render(App);
  const link = await screen.findByRole('link', { name: /2 possible mistakes/ });
  expect(link.getAttribute('href')).toBe('/activity/false-positive');
  expect(screen.getByText('Built-in protection')).toBeTruthy();
});

test('people who may not change rules only see them', async () => {
  serve({ 'GET /auth/me': me(['rules:read']), 'GET /rules': { body: [summary] } });
  router.go('/protection');
  render(App);
  expect(await screen.findByText('Old')).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Old' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Add rule' })).toBeNull();
  expect(screen.queryByLabelText('What Old does')).toBeNull();
});

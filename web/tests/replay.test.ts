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

const rule = { id: 'cust-1', name: 'Patch', mode: 'off', action: 'score', apps: [], ended: false };
const settings = { id: 'cust-1', name: 'Patch', mode: 'off' };
const result = {
  sample_percent: 10,
  available: 48000,
  examined: 48000,
  complete: true,
  without_body: 3,
  errors: 0,
  newly_blocked: 41,
  newly_allowed: 0,
  allowed_attacks: 0,
  newly_flagged: 0,
  cleared: 0,
  same: 47959,
  rules: [{ rule: 'cust-1', before: 0, after: 41 }],
  samples: [
    {
      change: 'blocked',
      time: 0,
      event: null,
      app: 'shop',
      method: 'GET',
      path: '/report',
      rules: [{ rule: 'cust-1', location: 'query:format' }],
    },
  ],
};
const scopes = ['apps:read', 'rules:read', 'config:read', 'replay'];
const routes = (more: string[] = []) => ({
  'GET /auth/me': {
    body: { name: 'a', role: 'admin', scopes: [...scopes, ...more], apps: [], recovery_codes: 9 },
  },
  'GET /apps': {
    body: [
      { name: 'shop', domains: ['shop.test'], mode: 'block', upstreams: [] },
      { name: 'blog', domains: ['blog.test'], mode: 'detect', upstreams: [] },
    ],
  },
  'GET /rules': { body: [rule, { ...rule, id: 'xss-001', mode: 'block' }] },
  'GET /rules/cust-1': { body: { settings, revision: 'r1', yaml: '' } },
});
const choose = async (label: string, value: string) =>
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
const pick = async (name: string) => fireEvent.click(await screen.findByRole('radio', { name }));
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));

test('a rule is tried as if it blocks, and then activated', async () => {
  const plan = { applied: false, version: null, diff: '-a\n+b\n', loosened: [], warnings: [] };
  const sent = serve({
    ...routes(['config:write']),
    'POST /replay': { body: result },
    'POST /rules/cust-1': { body: plan },
  });
  router.go('/protection/replay');
  render(App);
  await pick('Block with one rule');
  await screen.findByRole('option', { name: 'Patch (now: off)' });
  expect(screen.queryByRole('option', { name: 'Patch (now: block)' })).toBeNull();
  expect(await screen.findByText(/blog only records/)).toBeTruthy();
  await choose('Application', 'shop');
  expect(screen.queryByText(/blog only records/)).toBeNull();
  await pick('7 days');
  await press('Show the effect');
  expect(await screen.findByText('/report', { exact: false })).toBeTruthy();
  expect(screen.getByText(/3 recordings have no body/)).toBeTruthy();
  const replay = sent.find(({ path }) => path === '/replay');
  expect(replay?.body).toMatchObject({
    app: 'shop',
    rule: { id: 'cust-1', mode: 'block' },
    yaml: null,
    since_hours: 168,
    enforce: false,
  });

  await press('Start to block');
  expect(await screen.findByText('Patch: Block')).toBeTruthy();
  expect(sent.at(-1)?.body).toMatchObject({
    settings: { mode: 'block' },
    revision: 'r1',
    dry_run: true,
  });
});

test('a replay can be cancelled, and operators cannot activate anything', async () => {
  let finish: (() => void) | undefined;
  const sent = serve({ ...routes(), 'POST /replay': { body: result } });
  const answer = vi.mocked(fetch).getMockImplementation();
  vi.mocked(fetch).mockImplementation(async (request, options) => {
    if (finish === undefined && request instanceof Request && request.url.endsWith('/replay')) {
      const { signal } = request;
      await new Promise<void>((resolve, reject) => {
        finish = resolve;
        signal.addEventListener('abort', () => reject(signal.reason));
      });
    }
    return answer!(request, options);
  });
  router.go('/protection/replay');
  render(App);
  await press('Show the effect');
  await press('Cancel');
  expect(await screen.findByRole('button', { name: 'Show the effect' })).toBeTruthy();
  await vi.waitFor(() => expect(finish).toBeDefined());
  expect(screen.queryByRole('alert')).toBeNull();
  expect(sent.some(({ path }) => path === '/replay')).toBe(false);

  await press('Show the effect');
  expect(await screen.findByText(/41 more requests/)).toBeTruthy();
  await pick('Block with one rule');
  await press('Show the effect');
  expect(await screen.findByText(/41 more requests/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Start to block' })).toBeNull();
});

test('a rule that is ready can start to block, and others say why not', async () => {
  const item = { app: 'shop', rule: 'cust-1', name: 'Patch', days: 9, requests: 5000, events: 3 };
  const plan = { applied: false, version: null, diff: '-a\n+b\n', loosened: [], warnings: [] };
  const sent = serve({
    ...routes(['config:write', 'events:read']),
    'GET /alerts': { body: [] },
    'POST /rules/cust-1': { body: plan },
    'GET /readiness': {
      body: [
        { ...item, state: 'ready', why: '9 days without a suspected false positive' },
        {
          ...item,
          rule: 'xss-001',
          name: 'XSS',
          state: 'review',
          why: 'possible false positive groups: 2, review them first',
        },
        {
          ...item,
          app: 'blog',
          state: 'waiting',
          why: 'needs more data: 2 of 7 days and 800 of 1000 requests',
        },
      ],
    },
  });
  router.go('/protection/readiness');
  render(App);
  // The mode of the application is the reason there, and not the rule.
  expect(await screen.findByRole('button', { name: 'Open its protection mode' })).toBeTruthy();
  expect(screen.getByText('800 of 1,000 requests')).toBeTruthy();
  expect(screen.getByText(/real visitors in 2 places/)).toBeTruthy();
  const [first] = screen.getAllByRole('button', { name: 'Start to block' });
  await fireEvent.click(first!);
  expect(await screen.findByText('Patch: start to block')).toBeTruthy();
  expect(sent.at(-1)?.body).toMatchObject({ settings: { mode: 'block' }, dry_run: true });
});

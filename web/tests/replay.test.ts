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
    body: { name: 'a', role: 'admin', scopes: [...scopes, ...more], recovery_codes: 9 },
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
  await screen.findByRole('option', { name: /cust-1/ });
  expect(screen.queryByRole('option', { name: /xss-001/ })).toBeNull();
  await choose('Change to test', 'rule:cust-1');
  expect(await screen.findByText(/blog: not in Protect mode/)).toBeTruthy();
  await choose('Application', 'shop');
  expect(screen.queryByText(/not in Protect mode/)).toBeNull();
  await choose('Against', '168');
  await press('Run');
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

  await press('Enable and block');
  expect(await screen.findByText('cust-1: Protect')).toBeTruthy();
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
  await press('Run');
  await press('Cancel');
  expect(await screen.findByRole('button', { name: 'Run' })).toBeTruthy();
  await vi.waitFor(() => expect(finish).toBeDefined());
  expect(screen.queryByRole('alert')).toBeNull();
  expect(sent.some(({ path }) => path === '/replay')).toBe(false);

  await press('Run');
  expect(await screen.findByText('Result')).toBeTruthy();
  await choose('Change to test', 'rule:cust-1');
  await press('Run');
  expect(await screen.findByText('Result')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Enable and block' })).toBeNull();
});

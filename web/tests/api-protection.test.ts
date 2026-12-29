// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { endpoints, pick } from '../src/lib/api-list';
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
const me = (...scopes: string[]) => ({
  body: { name: 'a@shop.test', role: 'admin', scopes: ['config:read', ...scopes], apps: [], recovery_codes: 9 },
});
const app = { name: 'shop', domains: ['shop.test'], mode: 'block' };
const plan = { changes: ['api'], loosened: [], warnings: [], applied: false };
const document = {
  openapi: '3.0.3',
  paths: {
    '/orders/{id1}': {
      get: {
        parameters: [{ name: 'id1', in: 'path', required: true, schema: { type: 'integer' } }],
        'x-observed-requests': 40,
      },
    },
    '/orders': {
      get: { 'x-observed-requests': 1 },
      post: {
        requestBody: {
          content: {
            'application/json': {
              schema: { required: ['qty'], properties: { qty: { type: 'integer' }, note: {} } },
            },
          },
        },
        'x-observed-requests': 9,
      },
    },
  },
};
const settings = (schema: unknown) => ({
  body: { settings: { ...app, api: { schema } }, revision: 'r1', rules: [] },
});

test('a document becomes a list, and addresses can be left out', () => {
  const list = endpoints(document);
  expect(list.map(({ key, requests }) => [key, requests])).toEqual([
    ['get /orders/{id1}', 40],
    ['get /orders', 1],
    ['post /orders', 9],
  ]);
  expect(list[0]?.fields[0]).toMatchObject({ place: 'in the address', kind: 'whole number' });
  expect(list[2]?.fields).toEqual([
    { name: 'qty', place: 'in the body', kind: 'whole number', required: true },
    { name: 'note', place: 'in the body', kind: 'anything', required: false },
  ]);
  const left = pick(document, ['post /orders']);
  expect(endpoints(left).map(({ key }) => key)).toEqual(['post /orders']);
  expect(left.openapi).toBe('3.0.3');
  for (const strange of [null, [], 'text', { paths: 5 }]) expect(endpoints(strange)).toEqual([]);
});

test('what was learned is checked, approved, and only recorded at first', async () => {
  const sent = serve({
    'GET /auth/me': me('config:write'),
    'GET /apps': { body: [app] },
    'GET /apps/shop': settings({ learn: true, file: null, mode: 'detect' }),
    'GET /apps/shop/schema': { body: document },
    'POST /apps/shop/schema/approve': { body: { path: '/data/shop-1.json' } },
    'POST /apps/shop': { body: plan },
  });
  router.go('/protection/api');
  render(App);
  expect(await screen.findByText(/Found 3 addresses in 50 requests/)).toBeTruthy();
  await press('Check the list');
  const dialog = within(await screen.findByRole('dialog'));
  await fireEvent.click(dialog.getByLabelText('GET /orders'));
  await fireEvent.click(dialog.getByRole('button', { name: 'Approve 2 addresses' }));
  await screen.findByRole('button', { name: 'Apply' });
  const approved = sent.find(({ path }) => path.endsWith('/approve'))?.body;
  expect(endpoints(approved).map(({ key }) => key)).toEqual(['get /orders/{id1}', 'post /orders']);
  expect(sent.find(({ method, path }) => method === 'POST' && path === '/apps/shop')?.body).toMatchObject({
    settings: { api: { schema: { learn: false, file: '/data/shop-1.json', mode: 'detect' } } },
    revision: 'r1',
    dry_run: true,
  });
});

test('says what does not fit, and starts to block', async () => {
  const sent = serve({
    'GET /auth/me': me('config:write', 'events:read'),
    'GET /alerts': { body: [] },
    'GET /apps': { body: [app] },
    'GET /apps/shop': settings({ learn: false, file: '/data/shop-1.json', mode: 'detect' }),
    'GET /apps/shop/schema': { status: 404, body: { error: 'nothing' } },
    'POST /events/search': { body: [{}, {}] },
    'POST /apps/shop': { body: plan },
  });
  router.go('/protection/api');
  render(App);
  expect(await screen.findByText(/2 requests\s+did not fit in the last 24 hours/)).toBeTruthy();
  await press('Start to block');
  await screen.findByRole('button', { name: 'Apply' });
  expect(sent.at(-1)?.body).toMatchObject({
    settings: { api: { schema: { file: '/data/shop-1.json', mode: 'block' } } },
  });
});

test('someone who may only look gets no buttons to change', async () => {
  serve({
    'GET /auth/me': me(),
    'GET /apps': { body: [app] },
    'GET /apps/shop': settings(null),
    'GET /apps/shop/schema': { status: 404, body: { error: 'nothing' } },
  });
  router.go('/protection/api');
  render(App);
  expect(await screen.findByText('Not used')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Start learning' })).toBeNull();
});

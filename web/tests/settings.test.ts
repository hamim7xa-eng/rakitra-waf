// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { lineDiff } from '../src/lib/diff';
import { describe as inWords } from '../src/lib/permissions';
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
const scopes = ['accounts:write', 'audit:read', 'config:read', 'config:write'];
const me = { body: { name: 'a@shop.test', role: 'admin', scopes, apps: [], recovery_codes: 9 } };
const version = (id: number, note: string) => ({ id, time: id, actor: 'a@shop.test', note });

test('a diff keeps the lines around a change', () => {
  const before = ['a', 'b', 'c', 'd', 'e', 'f'].join('\n');
  expect(lineDiff(before, before)).toBe('');
  expect(lineDiff(before, before.replace('f', 'g'))).toBe(' …\n d\n e\n-f\n+g');
  expect(lineDiff('a\nb', 'x\na\nb')).toBe('+x\n a\n b');
  expect(lineDiff('a\nb\nc\nd', 'b\nc\nx\nd')).toBe('-a\n b\n c\n+x\n d');
});

test('permissions are described in words', () => {
  expect(inWords(['events:read', 'events:write', 'rules:read', 'backup:write', 'new:one'])).toEqual([
    'Rules (view)',
    'Events (view and change)',
    'Backups',
    'new:one',
  ]);
});

test('a token for some applications gets nothing of the whole server', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /tokens': { body: [] },
    'GET /apps': { body: [{ name: 'shop' }, { name: 'blog' }] },
    'POST /tokens': { body: { token: 'rkt_once', details: {} } },
  });
  router.go('/settings/token');
  render(App);
  expect(await screen.findByText('No program has access')).toBeTruthy();
  await press('Create token');
  const dialog = within(await screen.findByRole('dialog'));
  const choose = async (group: string, option: string) =>
    fireEvent.click(within(dialog.getByRole('group', { name: group })).getByLabelText(option));
  await fireEvent.input(dialog.getByLabelText('Which program is it for?'), {
    target: { value: 'Report' },
  });
  await choose('Events', 'Change');
  await choose('Configuration', 'Change');
  await choose('For which applications?', 'Only some');
  await fireEvent.click(dialog.getByLabelText('shop'));
  await choose('How long should it work?', '1 month');
  await fireEvent.click(dialog.getByRole('button', { name: 'Create token' }));
  expect(await screen.findByText('rkt_once')).toBeTruthy();
  expect(sent.find(({ method, path }) => method === 'POST' && path === '/tokens')?.body).toEqual({
    name: 'Report',
    scopes: ['events:read', 'events:write'],
    apps: ['shop'],
    expires_days: 30,
  });
});

test('access is a role and the applications it counts for', async () => {
  const user = {
    id: 2,
    name: 'Budi',
    email: 'budi@shop.test',
    role: 'viewer',
    state: 'active',
    created: 1,
    last_login: null,
    apps: [], recovery_codes: 9,
    sessions: 0,
  };
  const sent = serve({
    'GET /auth/me': me,
    'GET /users': { body: [{ ...user, id: 1, name: 'Ana', email: 'a@shop.test' }, user] },
    'GET /apps': { body: [{ name: 'shop' }, { name: 'blog' }] },
    'POST /users/2/role': { body: { message: '' } },
  });
  router.go('/settings/users');
  render(App);
  // Nobody can lock themselves out.
  expect(await screen.findByText('Another admin can change your account.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Change the access of Ana' })).toBeNull();
  await press('Change the access of Budi');
  await fireEvent.click(await screen.findByLabelText('Operator'));
  await fireEvent.click(await screen.findByLabelText('Only some'));
  // Nothing chosen would mean everything to the server.
  const submit = await screen.findByRole<HTMLButtonElement>('button', { name: 'Change access' });
  expect(submit.disabled).toBe(true);
  await fireEvent.click(await screen.findByLabelText('blog'));
  expect(submit.disabled).toBe(false);
  await fireEvent.click(submit);
  expect(await screen.findByText('Budi is now Operator for blog.')).toBeTruthy();
  expect(sent.find(({ path }) => path === '/users/2/role')?.body).toEqual({
    role: 'operator',
    apps: ['blog'],
  });
});

test('an admin always has all applications', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /users': { body: [] },
    'GET /apps': { body: [{ name: 'shop' }] },
    'POST /users/invite': { body: { token: 'once' } },
  });
  router.go('/settings/users');
  render(App);
  await press('Invite someone');
  await fireEvent.input(await screen.findByLabelText('Their email'), {
    target: { value: 'c@shop.test' },
  });
  await fireEvent.click(await screen.findByLabelText('Only some'));
  await fireEvent.click(await screen.findByLabelText('shop'));
  await fireEvent.click(await screen.findByLabelText('Admin'));
  expect(screen.queryByLabelText('shop')).toBeNull();
  await press('Make the invitation');
  expect(await screen.findByText('Give this code to c@shop.test')).toBeTruthy();
  expect(sent.find(({ path }) => path === '/users/invite')?.body).toMatchObject({
    role: 'admin',
    apps: [],
  });
});

test('a version shows what changed since the one before', async () => {
  const yaml: Record<number, string> = { 3: 'mode: block', 2: 'mode: detect', 1: 'mode: detect' };
  const detail = (id: number) => ({
    body: { version: version(id, ''), yaml: yaml[id], exceptions: [] },
  });
  serve({
    'GET /auth/me': me,
    'GET /config/versions': { body: [version(3, 'Block now'), version(2, ''), version(1, 'First')] },
    'GET /config/versions/3': detail(3),
    'GET /config/versions/2': detail(2),
    'GET /config/versions/1': detail(1),
  });
  router.go('/settings/configuration');
  render(App);
  await press('What changed in version 3');
  expect((await screen.findByText(/-mode: detect/)).textContent).toContain('-mode: detect');
  expect(screen.getByText(/\+mode: block/)).toBeTruthy();
  await press('Close');
  await press('What changed in version 2');
  expect(await screen.findByText(/The file did not change/)).toBeTruthy();
});

test('the audit log reads as sentences', async () => {
  const entry = {
    number: 2,
    time: Date.now(),
    actor: 'budi@shop.test',
    interface: 'web',
    action: 'user.role',
    object: 'ana@shop.test',
    address: '192.0.2.1',
    result: 'refused',
    detail: 'the last admin',
  };
  const sent = serve({
    'GET /auth/me': me,
    'POST /audit/search': { body: [entry, { ...entry, number: 1, action: 'new.action' }] },
  });
  router.go('/settings/audit');
  render(App);
  const [row, other] = (await screen.findAllByText('budi@shop.test')).map((name) =>
    name.closest('li'),
  );
  expect(row?.textContent).toContain('changed the access of a person');
  expect(row?.textContent).toContain('Did not work: the last admin');
  expect(other?.textContent).toContain('new.action');
  await fireEvent.click(screen.getByLabelText('7 days'));
  await vi.waitFor(() =>
    expect(sent.filter(({ path }) => path === '/audit/search').at(-1)?.body).toMatchObject({
      since_hours: 168,
    }),
  );
});

test('a file that was changed on the server is loaded again', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /alerts': { body: [] },
    'GET /config/versions': { body: [] },
    'POST /config/reload': { body: { apps: 2, warnings: [] } },
  });
  router.go('/settings/configuration');
  render(App);
  await fireEvent.click(await screen.findByRole('button', { name: 'Load the file again' }));
  expect(sent.some(({ path }) => path === '/config/reload')).toBe(false);
  await fireEvent.click(screen.getByRole('button', { name: 'Load' }));
  expect(await screen.findByText('The file was loaded. Applications: 2.')).toBeTruthy();
});

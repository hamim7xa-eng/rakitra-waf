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

const name = 'rakitra-waf-20261227-021409.rkbak';
const me = { body: { name: 'a', role: 'admin', scopes: ['backup:write'], apps: [], recovery_codes: 9 } };
const found = {
  schedule: 'off',
  keep: 7,
  passphrase_set: true,
  directory: '/var/lib/rakitra-waf/backups',
  files: [{ name, time: 1_798_337_649_000, bytes: 2048, automatic: false }],
  pending: null,
  error: null,
};

test('a restore needs the passphrase and a typed word', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /backups': { body: found },
    [`POST /backups/${name}/restore`]: () => ({
      body: { name, time: 0, version: '0.1.0', apps: 1, missing: [] },
    }),
    'GET /alerts': { body: [] },
  });
  router.go('/server/backup');
  render(App);
  const link = await screen.findByRole('link', { name: 'Download' });
  expect(link.getAttribute('href')).toBe(`/api/v1/backups/${name}/download`);
  await fireEvent.click(screen.getByRole('button', { name: 'Restore' }));
  const start = screen.getByRole('button', { name: 'Prepare restore' });
  expect((start as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.input(screen.getByLabelText('Passphrase of this backup'), {
    target: { value: 'a long passphrase' },
  });
  await fireEvent.input(screen.getByLabelText('Type "restore" to continue'), {
    target: { value: 'restore' },
  });
  await fireEvent.click(start);
  await vi.waitFor(() =>
    expect(sent.find((request) => request.path.endsWith('/restore'))?.body).toEqual({
      passphrase: 'a long passphrase',
    }),
  );
});

test('the first setup asks for a passphrase that is typed twice', async () => {
  const plan = { applied: false, version: null, diff: '+ x', loosened: [], warnings: [] };
  const sent = serve({
    'GET /auth/me': me,
    'GET /backups': { body: { ...found, passphrase_set: false, files: [] } },
    'POST /backups/settings': { body: plan },
    'GET /alerts': { body: [] },
  });
  router.go('/server/backup');
  render(App);
  expect(await screen.findByText('Backups are not set up yet')).toBeTruthy();
  const save = screen.getByRole<HTMLButtonElement>('button', { name: 'Review and save' });
  const type = (label: string, value: string) =>
    fireEvent.input(screen.getByLabelText(label), { target: { value } });
  await type('New passphrase', 'a long passphrase');
  await type('Repeat new passphrase', 'a long passphrose');
  expect(save.disabled).toBe(true);
  await type('Repeat new passphrase', 'a long passphrase');
  expect(save.disabled).toBe(false);
  await fireEvent.click(save);
  await screen.findByRole('button', { name: 'Apply' });
  expect(sent.find((request) => request.path === '/backups/settings')?.body).toMatchObject({
    schedule: 'daily',
    keep: 7,
    passphrase: 'a long passphrase',
  });
});

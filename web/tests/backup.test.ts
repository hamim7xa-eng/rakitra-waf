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
const me = { body: { name: 'a', role: 'admin', scopes: ['backup:write'], recovery_codes: 9 } };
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
  await fireEvent.input(screen.getAllByLabelText('Passphrase').at(-1)!, {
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

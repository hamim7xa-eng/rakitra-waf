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

const me = {
  body: {
    name: 'a',
    role: 'admin',
    scopes: ['config:read', 'config:write', 'events:read'],
    apps: [], recovery_codes: 9,
  },
};
const settings = {
  event_days: 30,
  recording: true,
  recording_days: 7,
  sample_percent: 10,
  audit_days: 365,
  max_mb: 1024,
  mask: ['national_id'],
};
const overview = { settings, bytes: 3_000_000, events: 12, recordings: 3, audit_entries: 4 };
const plan = {
  applied: false,
  version: null,
  diff: '+ x',
  loosened: ['events are kept for 7 days instead of 30, and older ones are deleted'],
  warnings: ['data older than the retention period is deleted permanently: 5 events'],
};

test('keeping less shows what is deleted and needs agreement', async () => {
  const sent = serve({
    'GET /auth/me': me,
    'GET /data': { body: overview },
    'POST /data': () => ({ body: plan }),
    'GET /alerts': { body: [] },
  });
  router.go('/settings/data');
  render(App);
  const days = await screen.findByLabelText('Events');
  await fireEvent.input(days, { target: { value: '7' } });
  await fireEvent.click(screen.getByRole('button', { name: 'Review and save' }));
  await screen.findByText(/deleted permanently: 5 events/);
  const apply = screen.getByRole('button', { name: 'Apply' });
  expect((apply as HTMLButtonElement).disabled).toBe(true);
  expect(sent.find((request) => request.path === '/data' && request.body)?.body).toEqual({
    settings: { ...settings, event_days: 7 },
    dry_run: true,
    accept_loosening: false,
  });
});

test('the export has everything that matches the filter', async () => {
  serve({
    'GET /auth/me': me,
    'GET /apps': { body: [] },
    'POST /events/search': { body: [] },
    'GET /alerts': { body: [] },
  });
  router.go('/activity');
  render(App);
  const link = await screen.findByRole('link', { name: 'Export JSON' });
  expect(link.getAttribute('href')).toBe('/api/v1/events/export?since_hours=24');
});

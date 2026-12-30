// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { reportLanguage } from '../src/lib/i18n';
import { layout } from '../src/lib/layout.svelte';
import { router } from '../src/lib/router.svelte';
import { serve } from './server';

beforeAll(() => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  if (layout.narrow) layout.toggleMenu();
  localStorage.clear();
  router.go('/');
});

const routes = {
  'GET /auth/me': {
    body: { name: 'a@shop.test', role: 'admin', scopes: ['config:read'], apps: [], recovery_codes: 9 },
  },
  'GET /version': { body: { version: '1.2.3' } },
};

test('the menu shows the version, and can be made small', async () => {
  serve(routes);
  router.go('/settings/language');
  render(App);
  expect(await screen.findAllByText('Version 1.2.3')).not.toHaveLength(0);
  await fireEvent.click(screen.getByRole('button', { name: 'Make the menu small' }));
  expect(localStorage.getItem('menu')).toBe('narrow');
  // Someone who cannot see the icons still hears the names.
  const menu = screen.getByRole('navigation', { name: 'Main menu' });
  const link = within(menu).getByRole('link', { name: 'Settings' });
  expect(link.getAttribute('title')).toBe('Settings');
  await fireEvent.click(screen.getByRole('button', { name: 'Show the whole menu' }));
  expect(localStorage.getItem('menu')).toBeNull();
});

test('reports can have another language than the panel', async () => {
  serve(routes);
  router.go('/settings/language');
  render(App);
  const choice = await screen.findByLabelText<HTMLSelectElement>('Language of reports');
  expect([...choice.options].map(({ value }) => value)).toEqual(['en', 'id', 'zh', 'ru', 'hi']);
  await fireEvent.change(choice, { target: { value: 'ru' } });
  expect(await screen.findByText(/Your next report has this language/)).toBeTruthy();
  expect(reportLanguage()).toBe('ru');
  // Without a choice it follows the panel, and English can still be chosen.
  localStorage.setItem('language', 'id');
  localStorage.removeItem('report-language');
  expect(reportLanguage()).toBe('id');
  localStorage.setItem('report-language', 'en');
  expect(reportLanguage()).toBe('en');
  localStorage.clear();
  expect(screen.getByLabelText<HTMLSelectElement>('Language').value).toBe('en');
});

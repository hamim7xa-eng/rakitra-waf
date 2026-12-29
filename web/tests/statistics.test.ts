// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { change, finished, roundUp, toCsv } from '../src/lib/statistics';
import Event from '../src/pages/event.svelte';
import Statistics from '../src/pages/statistics.svelte';
import { serve } from './server';
import { statistics } from './statistics-fixtures';

class Source {
  static all: Source[] = [];
  readyState = 1;
  onmessage?: (message: { data: string }) => void;
  onerror?: () => void;
  constructor(readonly url: string) {
    Source.all.push(this);
  }
  close() {
    this.readyState = 2;
  }
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  Source.all = [];
  location.hash = '';
});

const routes = { 'GET /apps': { body: [{ name: 'shop' }] }, 'GET /statistics': { body: statistics } };

test('charts can be read with the keyboard, without the period that is not over', async () => {
  serve(routes);
  render(Statistics);
  const chart = await screen.findByRole('slider', { name: 'Request' });
  await fireEvent.keyDown(chart, { key: 'End' });
  expect(chart.getAttribute('aria-valuetext')).toMatch(/: 800$/);
  // Charts of the same period show the same time.
  const blocked = screen.getByRole('slider', { name: 'Blocked' });
  expect(blocked.getAttribute('aria-valuetext')).toMatch(/: 9$/);
  await fireEvent.keyDown(chart, { key: 'ArrowLeft' });
  expect(chart.getAttribute('aria-valuetext')).toMatch(/: 500$/);
  expect(screen.getByText('140 ms')).toBeTruthy();
  expect(screen.getByText('Indonesia')).toBeTruthy();
});

test('shows each second, also after connecting again', async () => {
  vi.stubGlobal('EventSource', Source);
  serve(routes);
  render(Statistics);
  await fireEvent.click(screen.getByRole('checkbox', { name: 'Real-time' }));
  expect(await screen.findByText('Connecting…')).toBeTruthy();
  const pulse = (time: number, requests: number) => ({ time, requests, blocked: 1, flagged: 0 });
  const send = (...list: unknown[]) => Source.all[0]?.onmessage?.({ data: JSON.stringify(list) });
  send(pulse(1000, 4), pulse(2000, 7));
  send(pulse(1000, 4), pulse(2000, 7), pulse(3000, 42));
  expect(await screen.findByText(/42 requests\/s/)).toBeTruthy();
  const chart = screen.getByRole('slider', { name: /per second/ });
  expect(chart.getAttribute('aria-valuemax')).toBe('2');
  await fireEvent.click(screen.getByRole('checkbox', { name: 'Real-time' }));
  expect(Source.all[0]?.readyState).toBe(2);
});

test('links lead to the events they are about', async () => {
  location.hash = '#category=xss&app=shop&hours=30';
  const sent = serve({ ...routes, 'POST /events/search': { body: [] } });
  render(Event);
  await screen.findByText('No event fits all of these filters.');
  const search = sent.find((request) => request.path === '/events/search');
  expect(search?.body).toMatchObject({ category: 'xss', app: 'shop', since_hours: 168 });
});

test('computes what is shown', () => {
  expect(change(112, 100)).toBe('▲ 12%');
  expect(change(88, 100)).toBe('▼ 12%');
  expect(change(5, 0)).toBe('');
  expect([0, 2, 3, 11, 41, 99, 100, 101, 3421].map(roundUp)).toEqual([
    2, 2, 4, 20, 50, 100, 100, 200, 4000,
  ]);
  expect(finished(statistics.series, statistics.step, statistics.until)).toHaveLength(2);
  expect(toCsv(statistics).split('\r\n')[1]).toBe('2026-12-27T00:00:00.000Z,500,5,0,0,0');
});

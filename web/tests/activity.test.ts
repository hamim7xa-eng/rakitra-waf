// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { placeText, ruleTitle, settingOf } from '../src/lib/events';
import { formatAway } from '../src/lib/format';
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

const day = 24 * 3600 * 1000;
const event = {
  id: 'RKT-0000-0001',
  number: 1,
  time: Date.now() - 5 * 60_000,
  app: 'blog',
  action: 'blocked',
  status: 403,
  client: '203.0.113.7',
  country: 'ID',
  asn: null,
  method: 'POST',
  path: '/comments',
  score: 5,
  threshold: 5,
  rules: [{ rule: 'xss-001', location: 'body:comment' }],
  error: null,
};
const reason = {
  rule: 'xss-001',
  name: 'Cross-site scripting',
  location: 'body:comment',
  text: 'Body "comment" contains a script.',
  before: 'I had to put ',
  matched: '<script src=',
  after: '"/js/menu.js">',
};
const group = {
  app: 'blog',
  method: 'POST',
  path: '/comments',
  rule: 'xss-001',
  location: 'body:comment',
  events: 57,
  clients: 42,
  first: 1,
  last: Date.now(),
  example: event.id,
  why: '41 of 42 IPs never triggered any other rule',
};
const exception = {
  id: 3,
  app: 'blog',
  path: '/comments',
  methods: ['POST'],
  rules: ['xss-001'],
  location: 'body:comment',
  owner: 'Ana',
  reason: 'Readers share code',
  event: event.id,
  created: Date.now() - 10 * day,
  expires: Date.now() + 2 * day + 60_000,
  state: 'active',
  used: 12,
  last_used: Date.now(),
};
const ended = { ...exception, id: 2, reason: 'Old form', state: 'revoked' };
const scopes = [
  'events:read',
  'events:write',
  'exceptions:read',
  'exceptions:write',
  'rules:read',
  'apps:read',
];
const routes = {
  'GET /auth/me': { body: { name: 'a', role: 'admin', scopes, apps: [], recovery_codes: 9 } },
  'GET /alerts': { body: [] },
  'GET /apps': { body: [] },
  'GET /rules': { body: [{ id: 'xss-001', name: 'Cross-site scripting', detector: 'xss' }] },
  'GET /false-positives': { body: [group] },
  'GET /exceptions': { body: [exception, ended] },
  'GET /events/RKT-0000-0001': { body: { event, reasons: [reason], request: null } },
  'POST /events/search': { body: [event] },
  'POST /events/RKT-0000-0001/judge': { body: { message: '' } },
};
const press = async (name: string) =>
  fireEvent.click(await screen.findByRole('button', { name }));

test('asks about a possible mistake with what was sent, and lets it through after its effect', async () => {
  const impact = { examined: 900, newly_allowed: 57, allowed_attacks: 0 };
  const sent = serve({
    ...routes,
    'POST /exceptions': { body: { exception, impact, warnings: [] } },
  });
  router.go('/activity/false-positive');
  render(App);
  expect(
    await screen.findByRole('heading', { name: 'Looked like XSS, in the “comment” field' }),
  ).toBeTruthy();
  expect(await screen.findByText(/looks like a script that would run/)).toBeTruthy();
  expect(await screen.findByText('<script src=')).toBeTruthy();
  await press('Yes, let it through');
  await fireEvent.input(screen.getByLabelText('Why is this safe?'), {
    target: { value: 'Readers share code' },
  });
  await press('See the effect');
  expect((await screen.findByText(/requests recorded in the last 7 days/)).textContent).toMatch(
    /57\s+of the\s+900/,
  );
  await press('Let it through');
  expect(await screen.findByText(/This gets through until/)).toBeTruthy();
  const bodies = sent.filter(({ path, body }) => path === '/exceptions' && body);
  expect(bodies.map(({ body }) => (body as { dry_run: boolean }).dry_run)).toEqual([true, false]);
  expect(bodies[0]?.body).toMatchObject({ event: event.id, expires_hours: 720, rules: [] });
});

test('an attack can be marked, and that can be undone', async () => {
  const sent = serve(routes);
  router.go('/activity/false-positive');
  render(App);
  await press('No, an attack');
  await press('Undo');
  await vi.waitFor(() =>
    expect(sent.filter(({ path }) => path.endsWith('/judge')).map(({ body }) => body)).toEqual([
      { verdict: 'attack' },
      { verdict: 'mistake' },
    ]),
  );
});

test('an exception for one of several values names it', async () => {
  const rules = [...event.rules, { rule: 'sqli-001', location: 'body:name' }];
  const sent = serve({
    ...routes,
    'GET /events/RKT-0000-0001': {
      body: { event: { ...event, rules }, reasons: [reason], request: null },
    },
    'POST /exceptions': { body: { exception, impact: {}, warnings: [] } },
  });
  router.go('/activity');
  render(App);
  await press('XSS , RKT-0000-0001');
  await press('Yes, let it through');
  await fireEvent.change(screen.getByLabelText('Which value is safe?'), {
    target: { value: 'body:name' },
  });
  await fireEvent.input(screen.getByLabelText('Why is this safe?'), { target: { value: 'x' } });
  await press('See the effect');
  await vi.waitFor(() =>
    expect(sent.at(-1)?.body).toMatchObject({ location: 'body:name', rules: ['sqli-001'] }),
  );
});

test('exceptions say what gets through, and for how long', async () => {
  const sent = serve({ ...routes, 'POST /exceptions/3/revoke': { body: { message: '' } } });
  router.go('/activity/exceptions');
  render(App);
  expect(
    await screen.findByRole('heading', { name: 'XSS is not checked in the “comment” field' }),
  ).toBeTruthy();
  expect(screen.getByText('in 2 days')).toBeTruthy();
  expect(screen.getByText('Ends soon')).toBeTruthy();
  expect(screen.queryByText('“Old form”')).toBeNull();
  await fireEvent.click(screen.getByRole('radio', { name: 'Ended (1)' }));
  expect(screen.getByText('“Old form”')).toBeTruthy();
  await fireEvent.click(screen.getByRole('radio', { name: 'Active (1)' }));
  await press('End now');
  await fireEvent.click(screen.getAllByRole('button', { name: 'End now' }).at(-1)!);
  expect(await screen.findByText(/is checked again/)).toBeTruthy();
  expect(sent.some(({ path }) => path === '/exceptions/3/revoke')).toBe(true);
});

test('speaks in words instead of ids', () => {
  expect(placeText('query:id')).toBe('the “id” parameter');
  expect(placeText('body')).toBe('the form or data that was sent');
  expect(ruleTitle('rate:login')).toBe('Too many requests');
  expect(ruleTitle('cust-001', [{ id: 'cust-001', name: 'Old form' }])).toBe('Old form');
  expect(settingOf('access-country', 'shop')?.path).toBe('/protection/access');
  expect(settingOf('xss-001', 'shop')).toBeUndefined();
  expect(formatAway(1000, 1000)).toBe('just now');
  expect(formatAway(0, 7_200_000)).toBe('2 hours ago');
});

const incident = {
  id: 'INC-7F3A-91C2-04BD',
  client: '203.0.113.7',
  country: 'ID',
  asn: null,
  first: Date.now() - 9 * 60_000,
  last: Date.now() - 5 * 60_000,
  level: 'high',
  events: 13,
  not_blocked: 1,
  stages: [
    { stage: 'probe', first: 1, last: 2, events: 12, not_blocked: 0 },
    { stage: 'exploit', first: 3, last: 3, events: 1, not_blocked: 1 },
  ],
  apps: ['blog'],
};
const step = {
  stage: 'exploit',
  first: Date.now() - 5 * 60_000,
  last: Date.now() - 5 * 60_000,
  app: 'blog',
  title: 'XSS',
  rule: 'xss-001',
  action: 'flagged',
  events: 1,
  method: 'POST',
  path: '/comments',
  pages: 1,
  event: event.id,
};
const incidentRoutes = {
  ...routes,
  'POST /incidents/search': { body: [incident] },
  [`GET /incidents/${incident.id}`]: { body: { incident, steps: [step], left_out: 2 } },
};

test('an incident shows how far a visitor went, its events, and reports of it', async () => {
  const sent = serve(incidentRoutes);
  router.go('/activity/incidents');
  render(App);
  const row = await screen.findByRole('link', { name: /Looking around → Attacking/ });
  expect(screen.getByText('13 requests, 1 not blocked')).toBeTruthy();
  await fireEvent.click(screen.getByRole('radio', { name: 'High and up' }));
  await vi.waitFor(() => expect(sent.at(-1)?.body).toMatchObject({ level: 'high' }));
  await fireEvent.click(row);

  expect(await screen.findByText('12 requests, all blocked')).toBeTruthy();
  expect(screen.getByText('1 request, not blocked')).toBeTruthy();
  expect(screen.getAllByText('Not seen')).toHaveLength(3);
  expect(screen.getByText(/2\s+events are not in this list/)).toBeTruthy();
  for (const [name, format] of [['PDF', 'pdf'], ['HTML', 'html'], ['Markdown', 'md']]) {
    const link = screen.getByRole('link', { name: `Download ${name}` });
    expect(link.getAttribute('href')).toContain(`/${incident.id}/report?format=${format}&time_zone=`);
    expect(link.getAttribute('href')).toContain('&language=en');
  }
  await press('XSS , RKT-0000-0001');
  expect(await screen.findByText('Block ID')).toBeTruthy();
});

test('an event leads to its incident, and the list can show only that incident', async () => {
  const sent = serve({
    ...incidentRoutes,
    'GET /events/RKT-0000-0001': {
      body: { event: { ...event, incident: incident.id }, reasons: [reason], request: null },
    },
  });
  router.go('/activity');
  render(App);
  await press('XSS , RKT-0000-0001');
  await fireEvent.click(await screen.findByRole('link', { name: 'See what else this visitor did' }));
  await press('All events');
  expect(await screen.findByText(/Only events of/)).toBeTruthy();
  await vi.waitFor(() =>
    expect(sent.at(-1)).toMatchObject({ path: '/events/search', body: { incident: incident.id } }),
  );
  await press('Clear filters');
  await vi.waitFor(() => expect(sent.at(-1)?.body).toMatchObject({ incident: null }));
});

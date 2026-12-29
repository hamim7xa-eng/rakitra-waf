// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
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
  Element.prototype.scrollIntoView = () => {};
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
});

afterEach(() => {
  cleanup();
  router.go('/');
  localStorage.clear();
});

const event = {
  id: 'RKT-0000-0001',
  number: 1,
  time: Date.now() - 60_000,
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
const provider = (id: string, name: string, warning: string | null = null) => ({
  id,
  name,
  host: `api.${id}.com`,
  models: [{ id: `${id}-1`, tested: false }],
  training: 'Not used',
  kept: '30 days',
  place: 'Somewhere',
  warning,
  source: `https://${id}.com/terms`,
  read_on: '2026-12-29',
});
const state = {
  enabled: true,
  may_ask: true,
  provider: 'openai',
  model: 'openai-1',
  project: null,
  region: null,
  key: true,
  questions_per_day: 100,
  questions_left: 97,
  viewers_may_ask: false,
  send_marked_values: true,
  chat: {
    on: false,
    mode: 'off',
    may_chat: false,
    messages_per_day: 200,
    messages_per_person: 50,
    messages_left: 50,
    keep_days: 30,
  },
  providers: [provider('openai', 'OpenAI'), provider('deepseek', 'DeepSeek', 'Read this first.')],
};
const facts = [{ number: 1, about: 'The request of event 1', lines: ['Visitor: visitor 1'] }];
const names = [{ alias: 'visitor 1', name: '203.0.113.7' }];
const thinking = {
  id: 'a1',
  state: 'thinking',
  question: 'event',
  event: event.id,
  time: Date.now(),
  person: 'Ana',
  provider: 'OpenAI',
  model: 'openai-1',
  tested: false,
  looked: ['Similar events'],
  error: null,
  answer: null as unknown,
  facts: [] as typeof facts,
  names: [] as typeof names,
  helped: null,
};
const done = {
  ...thinking,
  state: 'done',
  facts,
  names,
  answer: {
    verdict: 'visitor',
    summary: 'A reader shares <b>code</b>.',
    reasons: [{ text: 'Many visitors did the same', facts: [1] }],
    steps: [
      { step: 'let_through', why: 'It is safe here', warning: 'This makes protection weaker.' },
      { step: 'unknown', why: 'x', warning: null },
      { step: 'do_nothing', why: 'It is rare', warning: null },
    ],
    note: null,
  },
};
const plan = { applied: false, version: null as number | null, diff: '+ x', loosened: ['facts are sent to DeepSeek'], warnings: [] };
const routes = (scopes: string[]) => ({
  'GET /auth/me': { body: { name: 'Ana', role: 'admin', scopes, apps: [], recovery_codes: 9 } },
  'GET /alerts': { body: [] },
  'GET /apps': { body: [] },
  'GET /rules': { body: [{ id: 'xss-001', name: 'Cross-site scripting', detector: 'xss' }] },
  'POST /events/search': { body: [event] },
  'GET /events/RKT-0000-0001': { body: { event, reasons: [], request: null } },
  'GET /advisor': { body: state as unknown },
  'GET /advisor/events/RKT-0000-0001': { body: null as unknown },
});
const people = ['events:read', 'events:write', 'exceptions:read', 'exceptions:write', 'rules:read'];
const press = async (name: string | RegExp) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const openEvent = async () => {
  router.go('/activity');
  render(App);
  await press(/RKT-0000-0001/);
  await screen.findByRole('heading', { name: 'Was this a real visitor?' });
};

test('asks, shows the answer with its facts, and opens the form for a step', async () => {
  let answer: unknown = thinking;
  const sent = serve({
    ...routes(people),
    'POST /advisor/facts': { body: { facts, names } },
    'POST /advisor/ask': { body: thinking },
    'GET /advisor/answers/a1': () => ({ body: answer }),
    'POST /advisor/answers/a1/feedback': { body: { message: '' } },
  });
  await openEvent();
  // It can be read before anything is sent.
  await press('See what is sent');
  expect(await screen.findByText('The request of event 1')).toBeTruthy();
  expect(sent.some(({ path }) => path === '/advisor/ask')).toBe(false);
  await press('Ask the Advisor');
  expect(await screen.findByText('OpenAI is reading the facts…')).toBeTruthy();
  expect(screen.getByText('Looks at: Similar events')).toBeTruthy();
  answer = done;
  const advice = within(await screen.findByRole('region', { name: 'AI Advisor' }));
  await waitFor(() => advice.getByRole('heading', { name: 'Probably a real visitor' }), {
    timeout: 3000,
  });
  // Text of a model is never read as HTML.
  expect(advice.getByText('A reader shares <b>code</b>.')).toBeTruthy();
  expect(advice.getByText(/It can be wrong/).textContent).toContain('not tested');
  expect(advice.getByText('This makes protection weaker.')).toBeTruthy();
  expect(advice.queryByText('x')).toBeNull();
  await fireEvent.click(advice.getByRole('button', { name: 'fact 1' }));
  expect(await advice.findByText('203.0.113.7')).toBeTruthy();
  await fireEvent.click(advice.getByRole('button', { name: 'Yes' }));
  expect(await advice.findByText('Thank you')).toBeTruthy();
  expect(sent.at(-1)?.body).toEqual({ helped: true });
  await fireEvent.click(advice.getByRole('button', { name: 'Open the form' }));
  // Seven days, and nothing is changed yet.
  const form = (await screen.findByLabelText('Why is this safe?')).closest('dialog');
  const week: HTMLInputElement = within(form!).getByRole('radio', { name: '7 days' });
  expect(week.checked).toBe(true);
  expect(sent.some(({ path }) => path === '/exceptions')).toBe(false);
});

test('explains a failure, and can be stopped', async () => {
  const again = vi.fn();
  serve({
    ...routes(people),
    'GET /advisor/events/RKT-0000-0001': { body: thinking },
    'POST /advisor/answers/a1/stop': { body: { ...thinking, state: 'stopped' } },
    'POST /advisor/ask': (body) => {
      again(body);
      return { body: { ...thinking, state: 'failed', error: 'OpenAI refused the API key.' } };
    },
  });
  await openEvent();
  await press('Stop');
  expect(await screen.findByText('Stopped. Nothing more is sent.')).toBeTruthy();
  await press('Ask again');
  expect(await screen.findByText('OpenAI refused the API key.')).toBeTruthy();
  expect(again).toHaveBeenCalledWith({ question: 'event', event: event.id, again: true });
});

test('there is no button while it is off, and none that would be refused', async () => {
  const off = { ...state, enabled: false };
  serve({ ...routes(people), 'GET /advisor': { body: off } });
  await openEvent();
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(screen.queryByRole('region', { name: 'AI Advisor' })).toBeNull();
  cleanup();

  // Someone who may not ask can still read.
  const reader = { ...state, may_ask: false };
  serve({
    ...routes(['events:read']),
    'GET /advisor': { body: reader },
    'GET /advisor/events/RKT-0000-0001': { body: done },
  });
  await openEvent();
  expect(await screen.findByText('Probably a real visitor')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Ask/ })).toBeNull();
  cleanup();

  const used = { ...state, questions_left: 0 };
  serve({ ...routes(people), 'GET /advisor': { body: used } });
  await openEvent();
  expect(await screen.findByText(/You can ask again after .*\d\d:\d\d/)).toBeTruthy();
  const button = screen.getByRole('button', { name: 'Ask the Advisor' });
  expect((button as HTMLButtonElement).disabled).toBe(true);
});

test('another company needs a key of its own and agreement', async () => {
  let answer = plan;
  const sent = serve({
    ...routes(['config:read', 'config:write', 'events:read']),
    'POST /advisor': () => ({ body: answer }),
    'POST /advisor/test': { body: { message: 'DeepSeek answered.' } },
  });
  router.go('/settings/advisor');
  render(App);
  expect(await screen.findByText('✓ An API key is stored')).toBeTruthy();
  expect(screen.queryByText('Read this first.')).toBeNull();
  await fireEvent.click(screen.getByRole('radio', { name: 'DeepSeek' }));
  expect(await screen.findByText('Read this first.')).toBeTruthy();
  const key: HTMLInputElement = screen.getByLabelText('API key');
  expect(key.type).toBe('password');
  await fireEvent.input(key, { target: { value: 'sk-1' } });
  await press('Test the connection');
  expect(await screen.findByText('DeepSeek answered.')).toBeTruthy();
  await press('Review and save');
  const apply = await screen.findByRole('button', { name: 'Apply' });
  expect((apply as HTMLButtonElement).disabled).toBe(true);
  await fireEvent.click(screen.getByLabelText('I agree that this data goes to DeepSeek'));
  answer = { ...plan, applied: true, version: 4 };
  await fireEvent.click(apply);
  expect(await screen.findByText(/Version 4 is active/)).toBeTruthy();
  const bodies = sent.filter(({ method, path }) => method === 'POST' && path === '/advisor');
  expect(bodies.at(-1)?.body).toMatchObject({
    enabled: true,
    provider: 'deepseek',
    model: 'deepseek-1',
    key: 'sk-1',
    accept_loosening: true,
    dry_run: false,
  });
});

const task = (title: string, more: object = {}) => ({
  title,
  apps: ['shop'],
  finding: null as string | null,
  facts: [1],
  done: false,
  ...more,
});
const first = {
  ...done,
  question: 'next',
  event: null,
  answer: {
    verdict: '',
    summary: 'The shop needs two things.',
    reasons: [],
    steps: [
      {
        step: 'open_finding',
        why: 'Passwords can be read',
        warning: null,
        task: task('Turn on HTTPS for shop', { finding: 'No HTTPS' }),
      },
      { step: 'open_mistakes', why: 'x', warning: null, task: task('Look at 4 mistakes', { done: true }) },
      {
        step: 'open_finding',
        why: 'Anyone can try',
        warning: 'Put your own IP on the list first.',
        task: task('Limit the sign-in page', { apps: [], finding: 'Remote' }),
      },
    ],
    note: 'Rakitra WAF moved what is urgent to the top.',
  },
};
const admin = ['apps:read', 'config:read', 'config:write', 'doctor:read', 'events:read'];

test('says what to do first, and leads to it', async () => {
  const asked = vi.fn();
  serve({
    ...routes(admin),
    'GET /doctor': { body: [] },
    'GET /advisor/next': { body: null },
    'POST /advisor/ask': (body) => {
      asked(body);
      return { body: first };
    },
  });
  router.go('/server');
  render(App);
  const card = within(await screen.findByRole('region', { name: 'What should I do first?' }));
  await fireEvent.click(card.getByRole('button', { name: 'Ask the Advisor' }));
  expect(await card.findByText('The shop needs two things.')).toBeTruthy();
  expect(asked).toHaveBeenCalledWith({ question: 'next', event: null, again: false });
  expect(card.queryByText('Not sure')).toBeNull();
  expect(card.getByText('Put your own IP on the list first.')).toBeTruthy();
  // What is done has no button, and neither has what is on this page already.
  expect(card.getByText('Done')).toBeTruthy();
  const buttons = card.getAllByRole('button', { name: /^Open: / });
  expect(buttons.map((button) => button.getAttribute('aria-label'))).toEqual([
    'Open: Turn on HTTPS for shop',
  ]);
  await fireEvent.click(card.getAllByRole('button', { name: 'fact 1' })[0]!);
  expect(await card.findByText('203.0.113.7')).toBeTruthy();
  await fireEvent.click(buttons[0]!);
  expect(router.path).toBe('/apps/shop/tls');
});

test('nobody was asked when there is nothing to do', async () => {
  const nothing = {
    ...first,
    id: '',
    provider: '',
    answer: { ...first.answer, summary: 'There is nothing that you have to do now.', steps: [], note: null },
  };
  serve({ ...routes(admin), 'GET /doctor': { body: [] }, 'GET /advisor/next': { body: nothing } });
  router.go('/server');
  render(App);
  expect(await screen.findByText(/Nothing was sent, because/)).toBeTruthy();
  expect(screen.queryByText('Did this help?')).toBeNull();
});

const readiness = (rule: string, app: string, events: number) => ({
  app,
  rule,
  name: `Rule ${rule}`,
  state: 'ready',
  why: '8 days without a suspected false positive',
  days: 8,
  requests: 5000,
  events,
});

test('says whether a rule can start to block, and leads to it', async () => {
  const asked = vi.fn();
  serve({
    ...routes(admin),
    'GET /apps': { body: [{ name: 'shop', mode: 'block' }, { name: 'blog', mode: 'detect' }] },
    'GET /readiness': {
      body: [readiness('r-1', 'shop', 4), readiness('r-2', 'shop', 0), readiness('r-1', 'blog', 7)],
    },
    'GET /rules/r-1': { body: { settings: { id: 'r-1', mode: 'detect' }, revision: 1 } },
    'GET /advisor/ready': { body: null },
    'POST /rules/r-1': { body: { ...plan, loosened: [] } },
    'POST /advisor/ask': (body) => {
      asked(body);
      const steps = [{ step: 'start_block', why: 'Only attacks', warning: 'It stops requests.' }];
      const answer = { ...done.answer, verdict: 'ready', summary: 'It found attacks.', steps };
      return { body: { ...done, question: 'ready', event: null, rule: 'r-1', answer } };
    },
  });
  router.go('/protection/readiness');
  render(App);
  // One for the application, one for the rule. Where nothing was found, there is nothing to ask.
  const buttons = await screen.findAllByRole('button', { name: 'Ask the Advisor' });
  expect(buttons).toHaveLength(2);
  await fireEvent.click(buttons[0]!);
  await fireEvent.click(buttons[1]!);
  await waitFor(() => expect(asked).toHaveBeenCalledTimes(2));
  expect(asked.mock.calls.map(([body]) => body)).toEqual([
    { question: 'ready', app: 'blog', again: false },
    { question: 'ready', rule: 'r-1', again: false },
  ]);
  await waitFor(() => expect(screen.getAllByText('It can start to block')).toHaveLength(2));
  // The person sees the change first, as with the button of the card.
  await fireEvent.click(screen.getAllByRole('button', { name: 'Start' })[1]!);
  expect(await screen.findByText('Rule r-1: start to block')).toBeTruthy();
});

test('shows an earlier answer about a rule to someone who may not ask', async () => {
  const answer = { ...done.answer, verdict: 'wait', summary: 'Customers write this.', steps: [] };
  serve({
    ...routes(admin),
    'GET /advisor': { body: { ...state, may_ask: false } },
    'GET /apps': { body: [{ name: 'shop', mode: 'block' }] },
    'GET /readiness': { body: [readiness('r-1', 'shop', 4)] },
    'GET /advisor/ready': { body: { ...done, question: 'ready', event: null, rule: 'r-1', answer } },
  });
  router.go('/protection/readiness');
  render(App);
  expect(await screen.findByText('Customers write this.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Ask again' })).toBeNull();
});

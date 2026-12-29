// SPDX-License-Identifier: AGPL-3.0-only
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import App from '../src/App.svelte';
import { chat as page, pieces } from '../src/lib/chat.svelte';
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
  page.start();
  router.go('/');
  localStorage.clear();
});

const settings = {
  on: true,
  mode: 'look',
  may_chat: true,
  messages_per_day: 200,
  messages_per_person: 50,
  messages_left: 49,
  keep_days: 30,
};
const advisor = {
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
  chat: settings,
  providers: [
    {
      id: 'openai',
      name: 'OpenAI',
      host: 'api.openai.com',
      models: [{ id: 'openai-1', tested: false }],
      training: 'Not used',
      kept: '30 days',
      place: 'Somewhere',
      warning: null,
      source: 'https://openai.com/terms',
      read_on: '2026-12-29',
    },
  ],
};
const incident = 'INC-0000-0000-0001';
const names = [
  { alias: 'visitor 1', name: '203.0.113.7' },
  { alias: 'incident 1', name: incident },
];
const thinking = {
  number: 1,
  time: Date.now(),
  text: 'What did 203.0.113.7 do?',
  sent: 'What did [visitor 1] do?',
  state: 'thinking',
  looked: [] as string[],
  facts: [] as unknown[],
  answer: [] as unknown[],
  error: null as string | null,
  provider: 'OpenAI',
  model: 'openai-1',
  tested: false,
};
const done = {
  ...thinking,
  state: 'done',
  looked: ['Incidents'],
  facts: [{ number: 1, about: 'Incidents', lines: ['visitor 1: 12 events'] }],
  answer: [
    {
      kind: 'found',
      text: `See ${incident}. <img src=x> INC-0000-0000-0009`,
      facts: [1],
      unknown: ['99'],
    },
    { kind: 'guess', text: 'It looks like a scanner.', facts: [], unknown: [] },
  ],
};
const talk = (messages: unknown[], more = {}) => ({
  id: 'c1',
  title: 'What did 203.0.113.7 do?',
  state: 'open',
  started: Date.now(),
  ends: Date.now() + 86_400_000,
  room: 29,
  messages,
  names,
  ...more,
});
const summary = {
  id: 'c1',
  title: 'What did 203.0.113.7 do?',
  state: 'open',
  started: Date.now(),
  last: Date.now(),
  messages: 1,
};
const me = (scopes: string[]) => ({
  body: { name: 'Ana', role: 'admin', scopes, apps: [], recovery_codes: 9 },
});
const routes = (scopes = ['events:read', 'advisor:chat']) => ({
  'GET /auth/me': me(scopes),
  'GET /alerts': { body: [] },
  'GET /apps': { body: [] },
  'GET /advisor': { body: advisor as unknown },
  'GET /advisor/chats': { body: [] as unknown[] },
});
const press = async (name: string | RegExp) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const open = () => {
  router.go('/chat');
  render(App);
};
const write = async (text: string) =>
  fireEvent.input(await screen.findByLabelText('Your question'), { target: { value: text } });

test('shows what is sent, asks, and explains the answer as text', async () => {
  let messages: unknown[] = [thinking];
  const sent = serve({
    ...routes(),
    'POST /advisor/chat-preview': { body: { sent: 'What did [visitor 1] do?', names } },
    'POST /advisor/chats': () => ({ body: talk([thinking]) }),
    'GET /advisor/chats/c1': () => ({ body: talk(messages) }),
  });
  open();
  await write('What did 203.0.113.7 do?');
  await press('See what is sent');
  expect(await screen.findByText('What did [visitor 1] do?')).toBeTruthy();
  expect(sent.some(({ method, path }) => method === 'POST' && path === '/advisor/chats')).toBe(false);

  await press('Send');
  expect(await screen.findByText('OpenAI is thinking…')).toBeTruthy();
  messages = [done];
  expect(await screen.findByText('Suggestion of the AI', {}, { timeout: 5000 })).toBeTruthy();
  // Only an ID that the server put back is a link, and nothing is HTML.
  const link = screen.getByRole('link', { name: incident });
  expect(link.getAttribute('href')).toBe(`/activity/incidents/${incident}`);
  expect(screen.queryByRole('link', { name: 'INC-0000-0000-0009' })).toBeNull();
  expect(document.querySelector('main img')).toBeNull();
  expect(screen.getByText(/<img src=x>/)).toBeTruthy();
  expect(screen.getByText(/so check it:/).textContent).toContain('99');
  await press('fact 1');
  expect(await screen.findByText('visitor 1: 12 events')).toBeTruthy();
  const said = sent.find(({ method, path }) => method === 'POST' && path === '/advisor/chats');
  expect(said?.body).toEqual({ text: 'What did 203.0.113.7 do?' });
});

test('stops, goes on, and deletes', async () => {
  let messages: unknown[] = [thinking];
  const sent = serve({
    ...routes(),
    'GET /advisor/chats': { body: [summary] },
    'GET /advisor/chats/c1': () => ({ body: talk(messages) }),
    'POST /advisor/chats/c1/stop': () => {
      messages = [{ ...thinking, state: 'stopped' }];
      return { body: talk(messages) };
    },
    'POST /advisor/chats/c1': () => ({ body: talk([...messages, { ...done, number: 2 }]) }),
    'POST /advisor/chats/c1/delete': { body: { message: '' } },
  });
  open();
  await press('Your conversations');
  await press(/^What did 203.0.113.7 do\?/);
  await press('Stop');
  expect(await screen.findByText('Stopped. Nothing more is sent.')).toBeTruthy();
  await write('And then?');
  await press('Send');
  expect(await screen.findByText('Suggestion of the AI')).toBeTruthy();
  await press('Your conversations');
  await press('Delete What did 203.0.113.7 do?');
  const dialog = await screen.findByRole('dialog', { name: 'Delete this conversation?' });
  await fireEvent.click(within(dialog).getByRole('button', { name: 'Delete' }));
  await waitFor(() =>
    expect(sent.some(({ path }) => path === '/advisor/chats/c1/delete')).toBe(true),
  );
  await waitFor(() => expect(screen.queryByText('Suggestion of the AI')).toBeNull());
});

test('keeps the text when it is refused, and says when a conversation is over', async () => {
  serve({
    ...routes(),
    'GET /advisor/chats': { body: [{ ...summary, state: 'ended' }] },
    'GET /advisor/chats/c1': { body: talk([done], { state: 'ended' }) },
    'POST /advisor/chats': { status: 429, body: { error: 'you sent all 50 messages of today' } },
  });
  open();
  await write('Hello');
  await press('Send');
  expect(await screen.findByText(/you sent all 50 messages/i)).toBeTruthy();
  expect(screen.getByLabelText<HTMLTextAreaElement>('Your question').value).toBe('Hello');
  await press('Your conversations');
  await press(/^What did 203.0.113.7 do\?/);
  expect(await screen.findByText(/A conversation ends after 24 hours/)).toBeTruthy();
  expect(screen.queryByLabelText('Your question')).toBeNull();
});

test('says that it is off, and is not there without the right', async () => {
  serve({
    ...routes(['events:read', 'advisor:chat', 'config:write']),
    'GET /advisor': { body: { ...advisor, chat: { ...settings, on: false, mode: 'off' } } },
  });
  open();
  expect(await screen.findByText('The AI chat is off')).toBeTruthy();
  expect(screen.queryByLabelText('Your question')).toBeNull();
  cleanup();
  const sent = serve(routes(['events:read']));
  open();
  await waitFor(() => expect(sent.some(({ path }) => path === '/auth/me')).toBe(true));
  await waitFor(() => expect(screen.queryByRole('link', { name: 'AI chat' })).toBeNull());
  expect(sent.some(({ path }) => path === '/advisor/chats')).toBe(false);
});

test('opens what was looked at and what was sent, and only fills in an idea', async () => {
  const sent = serve({
    ...routes(),
    'GET /advisor/chats': { body: [summary, { ...summary, id: 'c2', title: '', state: 'locked' }] },
    'GET /advisor/chats/c1': { body: talk([done]) },
  });
  open();
  // It is a menu of its own.
  const menu = await screen.findByRole('navigation', { name: 'Main menu' });
  const link = await within(menu).findByRole('link', { name: 'AI chat' });
  expect(link.getAttribute('href')).toBe('/chat');
  // The conversations are closed until someone opens them.
  expect(screen.queryByRole('button', { name: 'Delete the locked conversation' })).toBeNull();
  await press('Your conversations');
  // One that is locked can only be deleted.
  expect(await screen.findByRole('button', { name: 'Delete the locked conversation' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Uses something/ })).toBeNull();

  await press(/^What did 203.0.113.7 do\?/);
  await press('Looked at 1 thing');
  expect(screen.queryByText('visitor 1: 12 events')).toBeNull();
  await press(/^Incidents/);
  expect(await screen.findByText('visitor 1: 12 events')).toBeTruthy();
  await press('See what was sent');
  const dialog = await screen.findByRole('dialog', { name: 'What was sent' });
  expect(within(dialog).getByText('What did [visitor 1] do?')).toBeTruthy();
  await fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
  await press('Was anything not blocked?');
  expect(screen.getByLabelText<HTMLTextAreaElement>('Your question').value).toBe(
    'Was anything not blocked?',
  );
  expect(sent.some(({ method }) => method === 'POST')).toBe(false);
});

test('finds only the IDs that were given', () => {
  expect(pieces(`a ${incident}, RKT-0000-0001`, names)).toEqual([
    { text: 'a ' },
    { text: incident, incident },
    { text: ', RKT-0000-0001' },
  ]);
});

// SPDX-License-Identifier: AGPL-3.0-only
import { afterEach, expect, test } from 'vitest';
import hi from '../src/lib/languages/hi.json';
import id from '../src/lib/languages/id.json';
import ru from '../src/lib/languages/ru.json';
import zh from '../src/lib/languages/zh.json';
import { type Dictionary, fromServer, n, t, useDictionary } from '../src/lib/i18n';
import { textsOf } from './texts';

const files = new Map<string, Dictionary>(Object.entries({ id, zh, ru, hi }));
const empty: Dictionary = { panel: {}, server: {} };
const { texts, counted, unknown } = textsOf('src');

afterEach(() => useDictionary(empty));

/** `{name}` and `<b>`, which have to be in every language. */
const marks = (text: string) => (text.match(/\{\{?\w+\}?\}|<\/?\w+>/g) ?? []).sort();

test('every text of the panel is written in the code itself', () => {
  expect(unknown).toEqual([]);
  expect(texts.size).toBeGreaterThan(1000);
});

test.each([...files.keys()])('%s has every text, and nothing more', (code) => {
  const { panel } = files.get(code) ?? empty;
  const all = [...texts, ...counted];
  expect(all.filter((text) => !(text in panel))).toEqual([]);
  expect(Object.keys(panel).filter((text) => !texts.has(text) && !counted.has(text))).toEqual([]);
});

test.each([...files.keys()])('%s keeps the values and marks of each text', (code) => {
  const { panel, server } = files.get(code) ?? empty;
  const wrong = Object.entries({ ...panel, ...server }).filter(([english, found]) => {
    const forms = Array.isArray(found) ? found : [found];
    const expected = marks(english.replace(/#\w+$/, '')).join();
    return forms.some((form) => !form.trim() || marks(form).join() !== expected);
  });
  expect(wrong).toEqual([]);
});

test('Russian has three forms for a number', () => {
  const wrong = [...counted].filter((text) => (ru.panel as Dictionary['panel'])[text]?.length !== 3);
  expect(wrong).toEqual([]);
});

test('puts values in a text, also when it is about a number', () => {
  expect(t('Remove {name}', { name: 'shop' })).toBe('Remove shop');
  expect(n(1, '1 day left', '{count} days left')).toBe('1 day left');
  useDictionary(id);
  expect(n(3, '1 day left', '{count} days left')).toBe('3 hari lagi');
});

test('knows what the server says, also when a reason is inside', () => {
  const text = 'Parameter "q" contains a database command.';
  expect(fromServer(text)).toBe(text);
  useDictionary(id);
  expect(fromServer(text)).toBe('Parameter "q" berisi perintah basis data.');
  expect(fromServer('cannot connect: the server did not answer')).toBe(
    'tidak bisa tersambung: server tidak menjawab',
  );
  expect(fromServer('something new')).toBe('something new');
});

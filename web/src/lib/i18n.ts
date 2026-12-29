// SPDX-License-Identifier: AGPL-3.0-only
/**
 * The languages of the panel. The code has the English text, and the files in `languages/` have the
 * same text in another language. A text that is missing there stays English.
 *
 * The language is known before anything else is loaded (see main.ts), and a change loads the page
 * again. So `t` can be used anywhere, also outside of components.
 */
import { stored } from './stored';

export const languages = [
  { code: 'en', name: 'English', locale: 'en-GB' },
  { code: 'id', name: 'Bahasa Indonesia', locale: 'id' },
  { code: 'zh', name: '简体中文', locale: 'zh-Hans' },
  { code: 'ru', name: 'Русский', locale: 'ru' },
  { code: 'hi', name: 'हिन्दी', locale: 'hi' },
] as const;

export type Language = (typeof languages)[number]['code'];
type Values = Record<string, unknown>;
/** Several forms are for numbers: for Russian one, few, and many. */
export type Texts = Record<string, string | string[]>;
export type Dictionary = {
  /** Texts of the panel. */
  panel: Texts;
  /** Texts of the server, with `{1}` where it puts a value. */
  server: Texts;
};

const known = (code: string | undefined) =>
  languages.find((language) => language.code === code) ?? languages[0];

const current = known(stored.get('language'));
export const language: Language = current.code;
/** For dates and numbers. */
export const locale: string = current.locale;
/** For the names of countries and for lists. */
export const nameLocale: string = language === 'en' ? 'en' : locale;

function knownZone(name: string | undefined) {
  try {
    return name && new Intl.DateTimeFormat('en', { timeZone: name }) ? name : undefined;
  } catch {
    // The browser does not know this zone, or no longer.
    return undefined;
  }
}
/** Chosen by the person. Otherwise it is absent, and the browser uses the zone of the computer. */
export const timeZone = knownZone(stored.get('time-zone'));

/** The zone of all times on the screen, for a report. */
export const zoneName = timeZone ?? Intl.DateTimeFormat().resolvedOptions().timeZone ?? 'UTC';

/** Reports can have another language, because others read them. Until someone chooses one, it is the
    language of the panel. */
export const reportLanguage = (): Language =>
  known(stored.get('report-language') ?? stored.get('language')).code;

const files: Record<Exclude<Language, 'en'>, () => Promise<{ default: Dictionary }>> = {
  id: () => import('./languages/id.json'),
  zh: () => import('./languages/zh.json'),
  ru: () => import('./languages/ru.json'),
  hi: () => import('./languages/hi.json'),
};

let dictionary: Dictionary = { panel: {}, server: {} };
let patterns: { text: string; pattern: RegExp }[] = [];

/** Has to be done before the rest of the panel is loaded. */
export async function loadLanguage() {
  document.documentElement.lang = locale;
  if (language !== 'en') useDictionary((await files[language]()).default);
}

export function useDictionary(next: Dictionary) {
  dictionary = next;
  patterns = Object.entries(next.server)
    .filter(([english]) => english.includes('{1}'))
    // The most exact one first.
    .sort(([a], [b]) => b.length - a.length)
    .map(([english, text]) => ({
      text: String(text),
      pattern: new RegExp(
        `^${english
          .split(/\{\d+\}/)
          .map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
          .join('([^]+?)')}$`,
      ),
    }));
}

/** Puts values in the places with their name. Other places stay. */
export const fill = (text: string, values: Values) =>
  text.replace(/\{(\w+)\}/g, (place, name: string) =>
    name in values ? String(values[name] ?? '') : place,
  );

const first = (text: string | string[] | undefined) => (Array.isArray(text) ? text.at(-1) : text);

/**
 * A text in the language of the panel, with values in its places: `t('Remove {name}', { name })`.
 * What comes after `#` only tells two meanings of the same word apart: `t('Light#difficulty')`.
 */
export const t = (english: string, values: Values = {}): string =>
  fill(first(dictionary.panel[english]) ?? english.replace(/#\w+$/, ''), values);

const count = new Intl.NumberFormat(locale);
const plural = new Intl.PluralRules(nameLocale);

/** A text about a number of things: `n(3, '1 day', '{count} days')`. */
export function n(number: number, one: string, many: string, values: Values = {}): string {
  const all = { count: count.format(number), ...values };
  const forms = dictionary.panel[many];
  if (!forms) return fill(number === 1 ? one : many, all);
  if (!Array.isArray(forms)) return fill(forms, all);
  const place = { one: 0, few: 1 }[plural.select(number) as string] ?? forms.length - 1;
  return fill(forms[place] ?? many, all);
}

/** What the server says, which is always English. Unknown texts stay as they are. */
export function fromServer(text: string): string {
  const exact = first(dictionary.server[text]);
  if (exact) return exact;
  for (const { pattern, text: translated } of patterns) {
    const found = pattern.exec(text);
    // A value can be a text of the server too, such as the reason after "cannot connect".
    if (found)
      return translated.replace(/\{(\d+)\}/g, (_, place) => fromServer(found[Number(place)] ?? ''));
  }
  return text;
}

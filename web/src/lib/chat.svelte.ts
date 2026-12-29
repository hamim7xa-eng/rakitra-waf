// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';
import { t } from './i18n';

export type Part = Schemas['ChatPart'];

/** What the chat page begins with. It stays while someone looks at another page. */
class Chat {
  /** Text that is not sent yet. */
  draft = $state('');
  /** The conversation that is open. */
  id = $state<string>();

  /** A new conversation, with a text that the person can change before sending it. */
  start = (draft = '') => {
    this.draft = draft;
    this.id = undefined;
  };
}

export const chat = new Chat();

export const labels: Record<string, string> = {
  guess: t('Suggestion of the AI'),
  general: t('In general'),
  advice: t('What you could do'),
};

export type Piece = { text: string; event?: string; incident?: string };

const IDS = /\b(?:RKT-[0-9A-F]{4}-[0-9A-F]{4}|INC-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4})\b/g;

/**
 * Splits a text at the IDs that the server put back. Only those become a button, and it opens a page
 * of this panel. A model does not know these IDs, so it cannot make up one that works.
 */
export function pieces(text: string, names: Schemas['KnownAs'][]): Piece[] {
  const known = new Map(names.map(({ name, alias }) => [name, alias]));
  const found: Piece[] = [];
  let from = 0;
  for (const match of text.matchAll(IDS)) {
    const kind = known.get(match[0])?.split(' ')[0];
    if (kind !== 'event' && kind !== 'incident') continue;
    if (match.index > from) found.push({ text: text.slice(from, match.index) });
    found.push({ text: match[0], [kind]: match[0] });
    from = match.index + match[0].length;
  }
  if (from < text.length) found.push({ text: text.slice(from) });
  return found;
}

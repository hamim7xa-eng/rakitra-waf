// SPDX-License-Identifier: AGPL-3.0-only
/** What a program may do with a token, in words. The names are those of `access.rs`. */
export type Area = {
  label: string;
  text: string;
  view?: string;
  change?: string;
  /** What to call `change`, when that word would mislead. */
  verb?: string;
};

/** These can be limited to some applications. The server refuses that for the others. */
export const appAreas: Area[] = [
  {
    label: 'Applications',
    text: 'Changing means turning protection on or off.',
    view: 'apps:read',
    change: 'apps:mode',
  },
  { label: 'Rules', text: 'What is looked for in requests.', view: 'rules:read' },
  {
    label: 'IPs and countries',
    text: 'Who may open the applications.',
    view: 'access:read',
    change: 'access:write',
  },
  {
    label: 'Events',
    text: 'Changing means deciding if it was a real visitor.',
    view: 'events:read',
    change: 'events:write',
  },
  {
    label: 'Exceptions',
    text: 'What is let through on purpose.',
    view: 'exceptions:read',
    change: 'exceptions:write',
  },
  {
    label: 'Try a change',
    text: 'Test a rule on requests from the past.',
    change: 'replay',
    verb: 'Allow',
  },
  {
    label: 'AI Advisor',
    text: 'Ask about an event. It only gets to see what the token may view.',
    change: 'advisor:ask',
    verb: 'Allow',
  },
];

export const serverAreas: Area[] = [
  {
    label: 'Configuration',
    text: 'All settings, also those of applications and rules.',
    view: 'config:read',
    change: 'config:write',
  },
  { label: 'Security check', text: 'Look for ways around the protection.', view: 'doctor:read' },
  { label: 'Audit log', text: 'Who did what in the panel.', view: 'audit:read' },
  {
    label: 'Backups',
    text: 'Make, download, and restore them.',
    change: 'backup:write',
    verb: 'Allow',
  },
  {
    label: 'Updates',
    text: 'Look for new versions and prepare them.',
    change: 'update:write',
    verb: 'Allow',
  },
];

/** `none`, `view` or `change`. */
export type Level = string;

export const levels = ({ view, change, verb }: Area) => [
  { value: 'none', label: 'No' },
  ...(view ? [{ value: 'view', label: 'View' }] : []),
  ...(change ? [{ value: 'change', label: verb ?? 'Change' }] : []),
];

/** Someone who may change something can see it too. */
export const scopesOf = ({ view, change }: Area, level: Level): string[] =>
  [level === 'none' ? undefined : view, level === 'change' ? change : undefined].filter(
    (scope) => scope !== undefined,
  );

/** The other way around: `Events (view)`. Names this panel does not know stay as they are. */
export function describe(scopes: string[]): string[] {
  const left = new Set(scopes);
  const found = [...appAreas, ...serverAreas].flatMap(({ label, view, change, verb }) => {
    const may = [
      view && left.delete(view) ? 'view' : '',
      change && left.delete(change) && !verb ? 'change' : '',
    ].filter(Boolean);
    const allowed = verb && change && scopes.includes(change);
    if (allowed) return [label];
    return may.length ? [`${label} (${may.join(' and ')})`] : [];
  });
  return [...found, ...left];
}

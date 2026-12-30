// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, type Schemas } from './api/client';
import type { Mode } from './apps';
import type { Send } from './components/review.svelte';
import { t } from './i18n';

/** The server leaves out what a condition does not use. */
export type Condition = Partial<
  Omit<Schemas['ConditionConfig'], 'all' | 'any' | 'not'> & {
    all: Condition[];
    any: Condition[];
    not: Condition;
  }
>;

export type RuleSettings = Omit<Required<Schemas['RuleConfig']>, 'when' | 'upload'> & {
  when: Condition | null;
  upload: Required<Schemas['UploadConfig']> | null;
};

/** What a rule does, which is not the mode of an application. */
export const ruleModes: Record<Mode, string> = {
  block: t('Block'),
  detect: t('Only record'),
  off: t('Off'),
};

export const actionText = ({ action, score }: { action: Schemas['RuleAction']; score: number }) =>
  ({
    score: t('Adds {score} to the score', { score }),
    block: t('Blocks right away'),
    allow: t('Skips the rules after it'),
  })[action];

export const detectorNames: Record<Schemas['DetectorName'], string> = {
  command_injection: t('Command injection'),
  crlf: t('CRLF injection'),
  data_leak: t('Data leak'),
  error_leak: t('Error leak'),
  ldap_injection: t('LDAP injection'),
  malformed_body: t('Broken body'),
  path_traversal: t('Path traversal'),
  sql_injection: t('SQL injection'),
  ssrf: 'SSRF',
  upload: t('Upload'),
  webshell: t('Webshell'),
  xpath_injection: t('XPath injection'),
  xss: 'XSS',
  xxe: 'XXE',
};

/** What each detector stops, for people who do not know its name. */
export const detectorAbout: Record<Schemas['DetectorName'], string> = {
  command_injection: t('Stops commands that would run on your server.'),
  crlf: t('Stops line breaks that add false headers to an answer.'),
  data_leak: t('Finds keys and passwords in the answers of your application.'),
  error_leak: t('Finds error details in answers that help attackers.'),
  ldap_injection: t('Stops commands for a user directory, such as Active Directory.'),
  malformed_body: t('Finds data that breaks its own format, which can hide an attack.'),
  path_traversal: t('Stops attempts to read files outside your website.'),
  sql_injection: t('Stops commands that would read or change your database.'),
  ssrf: t('Stops attempts to reach your internal network through your application.'),
  upload: t('Stops uploads of files that could run on your server.'),
  webshell: t('Stops programs that take over a server.'),
  xpath_injection: t('Stops commands for data that is stored as XML.'),
  xss: t('Stops scripts that would run in the browser of your visitors.'),
  xxe: t('Stops XML that reads files of your server.'),
};

export const fieldNames: Record<string, string> = {
  path: 'Page address',
  args: t('Any parameter'),
  'param:': t('Parameter named'),
  query: t('Whole query'),
  body: t('Whole body'),
  'header:': t('Header named'),
  'cookie:': t('Cookie named'),
  filename: t('Name of an uploaded file'),
  method: t('Method'),
  ip: t('IP of the visitor'),
  country: t('Country of the visitor'),
  asn: t('Network (ASN) of the visitor'),
};

export const operatorNames = {
  equals: t('equals'),
  'not equals': t('does not equal'),
  contains: t('contains'),
  'not contains': t('does not contain'),
  starts_with: t('starts with'),
  'not starts_with': t('does not start with'),
  ends_with: t('ends with'),
  'not ends_with': t('does not end with'),
  regex: t('matches the pattern (regex)'),
  'not regex': t('does not match the pattern (regex)'),
  in: t('is one of'),
  'not in': t('is not one of'),
  greater_than: t('is greater than'),
  less_than: t('is less than'),
  exists: t('exists'),
  'not exists': t('does not exist'),
};

export type Operator = keyof typeof operatorNames;

/** One line of the visual editor. */
export type Row = {
  /** Ends with a colon when it needs a name. */
  field: string;
  name: string;
  operator: Operator;
  value: string;
  ignoreCase: boolean;
};

export type Rows = { any: boolean; list: Row[] };

const texts = ['equals', 'contains', 'starts_with', 'ends_with', 'regex'] as const;

export const emptyRow = (): Row => ({
  field: 'path',
  name: '',
  operator: 'starts_with',
  value: '',
  ignoreCase: false,
});

export const needsValue = (row: Row) => !row.operator.endsWith('exists');

/** `undefined` when the condition has more than the visual editor can show. */
export function toRows(when: Condition | null): Rows | undefined {
  if (!when) return { any: false, list: [] };
  const list: Row[] = [];
  for (const item of when.all ?? when.any ?? [when]) {
    const row = toRow(item);
    if (!row) return undefined;
    list.push(row);
  }
  return { any: Boolean(when.any), list };
}

function toRow(item: Condition): Row | undefined {
  const inner = item.not ?? item;
  if (!inner.field) return undefined;
  const [kind = '', ...name] = inner.field.split(/(?<=^(?:header|cookie|param):)/);
  const row = { field: kind, name: name.join(''), ignoreCase: inner.ignore_case ?? false };
  if (!(kind in fieldNames)) return undefined;
  const turned = (operator: string) => (item.not ? `not ${operator}` : operator) as Operator;
  if (inner.exists != null) {
    const present = inner.exists !== Boolean(item.not);
    return { ...row, operator: present ? 'exists' : 'not exists', value: '' };
  }
  for (const operator of texts) {
    const value = inner[operator];
    if (value != null) return { ...row, operator: turned(operator), value };
  }
  if (inner.in && !inner.in.some((value) => value.includes(',') || value !== value.trim())) {
    return { ...row, operator: turned('in'), value: inner.in.join(', ') };
  }
  if (item.not) return undefined;
  if (inner.greater_than != null) {
    return { ...row, operator: 'greater_than', value: String(inner.greater_than) };
  }
  if (inner.less_than != null) {
    return { ...row, operator: 'less_than', value: String(inner.less_than) };
  }
  return undefined;
}

export function toCondition({ any, list }: Rows): Condition | null {
  const items = list.map(fromRow);
  if (items.length < 2) return items[0] ?? null;
  return any ? { any: items } : { all: items };
}

function fromRow({ field, name, operator, value, ignoreCase }: Row): Condition {
  const base: Condition = { field: field.endsWith(':') ? field + name.trim() : field };
  if (operator === 'exists') return { ...base, exists: true };
  if (operator === 'not exists') return { ...base, exists: false };
  const plain = operator.replace('not ', '');
  if (plain === 'greater_than' || plain === 'less_than') return { ...base, [plain]: Number(value) };
  if (ignoreCase) base.ignore_case = true;
  const values = value
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean);
  const inner = { ...base, [plain]: plain === 'in' ? values : value };
  return operator.startsWith('not ') ? { not: inner } : inner;
}

/** `cust-003`, when `cust-002` is the highest one. */
export function nextId(prefix: string, ids: string[]): string {
  const numbers = ids
    .filter((id) => id.startsWith(`${prefix}-`))
    .map((id) => Number(id.slice(prefix.length + 1)))
    .filter(Number.isInteger);
  return `${prefix}-${String(Math.max(0, ...numbers) + 1).padStart(3, '0')}`;
}

export function newRule(patch: boolean, ids: string[]): RuleSettings {
  return {
    id: nextId(patch ? 'vp' : 'cust', ids),
    name: '',
    detector: null,
    when: toCondition({ any: false, list: [emptyRow()] }),
    mode: 'detect',
    action: patch ? 'block' : 'score',
    score: 5,
    apps: [],
    upload: null,
    note: null,
    expires: null,
  };
}

/** Another mode for a rule, which is only shown until someone agrees. */
export async function modeChange(id: string, mode: Mode) {
  const params = { path: { id } };
  const { settings, revision } = await ask(api.GET('/api/v1/rules/{id}', { params }));
  const send: Send = (step) => {
    const body = { settings: { ...settings, mode }, revision, note: '', ...step };
    return ask(api.POST('/api/v1/rules/{id}', { params, body }));
  };
  return { send, plan: await send({ dry_run: true, accept_loosening: false }) };
}

const fieldText = ({ field, name }: Row) =>
  field.endsWith(':')
    ? {
        'param:': t('the “{name}” parameter', { name }),
        'header:': t('the “{name}” header', { name }),
        'cookie:': t('the “{name}” cookie', { name }),
      }[field]
    : {
        path: t('the page address'),
        args: t('any parameter'),
        query: t('the query'),
        body: t('the body'),
        filename: t('the name of an uploaded file'),
        method: t('the method'),
        ip: t('the IP of the visitor'),
        country: t('the country of the visitor'),
        asn: t('the network of the visitor'),
      }[field];

/** `the page address starts with “/admin”`. Nothing when it is too complex, or not complete. */
export function conditionText(when: Condition | null): string | undefined {
  const rows = toRows(when);
  if (!rows?.list.length) return undefined;
  const parts: string[] = [];
  for (const row of rows.list) {
    const incomplete = (needsValue(row) && !row.value.trim()) || (row.field.endsWith(':') && !row.name);
    if (incomplete) return undefined;
    const value = needsValue(row) ? ` “${row.value}”` : '';
    parts.push(`${fieldText(row)} ${operatorNames[row.operator]}${value}`);
  }
  return parts.join(rows.any ? t(', or ') : t(', and '));
}

type Example = { title: string; name: string; when: Condition };
const admin = { field: 'path', starts_with: '/admin' };
/** To start a rule from. All of them block right away once the rule blocks. */
export const ruleExamples: Example[] = [
  {
    title: t('Close a page'),
    name: t('Close the old login page'),
    when: { field: 'path', starts_with: '/old-login' },
  },
  {
    title: t('Admin pages only from the office'),
    name: t('Admin pages only from the office'),
    when: { all: [admin, { not: { field: 'ip', in: ['203.0.113.0/24'] } }] },
  },
  {
    title: t('Admin pages only from one country'),
    name: t('Admin pages only from Indonesia'),
    when: { all: [admin, { not: { field: 'country', in: ['ID'] } }] },
  },
  {
    title: t('Refuse a program by its name'),
    name: t('Refuse scanners'),
    when: { field: 'header:user-agent', contains: 'sqlmap', ignore_case: true },
  },
  {
    title: t('Allow only letters in one parameter'),
    name: t('Letters only in “format”'),
    when: {
      all: [
        { field: 'path', equals: '/report' },
        { field: 'param:format', regex: '[^a-z]' },
      ],
    },
  },
];

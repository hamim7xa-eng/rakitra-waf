// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, type Schemas } from './api/client';
import type { Mode } from './apps';
import type { Send } from './components/review.svelte';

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
  block: 'Block',
  detect: 'Only record',
  off: 'Off',
};

export const actionText = ({ action, score }: { action: Schemas['RuleAction']; score: number }) =>
  ({
    score: `Adds ${score} to the score`,
    block: 'Blocks right away',
    allow: 'Skips the rules after it',
  })[action];

export const detectorNames: Record<Schemas['DetectorName'], string> = {
  command_injection: 'Command injection',
  crlf: 'CRLF injection',
  data_leak: 'Data leak',
  error_leak: 'Error leak',
  ldap_injection: 'LDAP injection',
  malformed_body: 'Broken body',
  path_traversal: 'Path traversal',
  sql_injection: 'SQL injection',
  ssrf: 'SSRF',
  upload: 'Upload',
  webshell: 'Webshell',
  xpath_injection: 'XPath injection',
  xss: 'XSS',
  xxe: 'XXE',
};

/** What each detector stops, for people who do not know its name. */
export const detectorAbout: Record<Schemas['DetectorName'], string> = {
  command_injection: 'Stops commands that would run on your server.',
  crlf: 'Stops line breaks that add false headers to an answer.',
  data_leak: 'Finds keys and passwords in the answers of your application.',
  error_leak: 'Finds error details in answers that help attackers.',
  ldap_injection: 'Stops commands for a user directory, such as Active Directory.',
  malformed_body: 'Finds data that breaks its own format, which can hide an attack.',
  path_traversal: 'Stops attempts to read files outside your website.',
  sql_injection: 'Stops commands that would read or change your database.',
  ssrf: 'Stops attempts to reach your internal network through your application.',
  upload: 'Stops uploads of files that could run on your server.',
  webshell: 'Stops programs that take over a server.',
  xpath_injection: 'Stops commands for data that is stored as XML.',
  xss: 'Stops scripts that would run in the browser of your visitors.',
  xxe: 'Stops XML that reads files of your server.',
};

export const fieldNames: Record<string, string> = {
  path: 'Page address',
  args: 'Any parameter',
  'param:': 'Parameter named',
  query: 'Whole query',
  body: 'Whole body',
  'header:': 'Header named',
  'cookie:': 'Cookie named',
  filename: 'Name of an uploaded file',
  method: 'Method',
  ip: 'IP of the visitor',
  country: 'Country of the visitor',
  asn: 'Network (ASN) of the visitor',
};

export const operatorNames = {
  equals: 'equals',
  'not equals': 'does not equal',
  contains: 'contains',
  'not contains': 'does not contain',
  starts_with: 'starts with',
  'not starts_with': 'does not start with',
  ends_with: 'ends with',
  'not ends_with': 'does not end with',
  regex: 'matches the pattern (regex)',
  'not regex': 'does not match the pattern (regex)',
  in: 'is one of',
  'not in': 'is not one of',
  greater_than: 'is greater than',
  less_than: 'is less than',
  exists: 'exists',
  'not exists': 'does not exist',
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
    ? `the “${name}” ${{ 'param:': 'parameter', 'header:': 'header', 'cookie:': 'cookie' }[field]}`
    : {
        path: 'the page address',
        args: 'any parameter',
        query: 'the query',
        body: 'the body',
        filename: 'the name of an uploaded file',
        method: 'the method',
        ip: 'the IP of the visitor',
        country: 'the country of the visitor',
        asn: 'the network of the visitor',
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
  return parts.join(rows.any ? ', or ' : ', and ');
}

type Example = { title: string; name: string; when: Condition };
const admin = { field: 'path', starts_with: '/admin' };
/** To start a rule from. All of them block right away once the rule blocks. */
export const ruleExamples: Example[] = [
  {
    title: 'Close a page',
    name: 'Close the old login page',
    when: { field: 'path', starts_with: '/old-login' },
  },
  {
    title: 'Admin pages only from the office',
    name: 'Admin pages only from the office',
    when: { all: [admin, { not: { field: 'ip', in: ['203.0.113.0/24'] } }] },
  },
  {
    title: 'Admin pages only from one country',
    name: 'Admin pages only from Indonesia',
    when: { all: [admin, { not: { field: 'country', in: ['ID'] } }] },
  },
  {
    title: 'Refuse a program by its name',
    name: 'Refuse scanners',
    when: { field: 'header:user-agent', contains: 'sqlmap', ignore_case: true },
  },
  {
    title: 'Allow only letters in one parameter',
    name: 'Letters only in “format”',
    when: {
      all: [
        { field: 'path', equals: '/report' },
        { field: 'param:format', regex: '[^a-z]' },
      ],
    },
  },
];

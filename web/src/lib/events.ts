// SPDX-License-Identifier: AGPL-3.0-only
import { detectorNames } from './rules';

/** `body:note` as words. The server has the same in its explanations. */
export function placeText(location: string): string {
  const [source = '', ...rest] = location.split(':');
  const name = rest.join(':');
  const kinds: Record<string, string> = {
    query: 'parameter',
    body: 'field',
    header: 'header',
    cookie: 'cookie',
  };
  if (name && kinds[source]) return `the “${name}” ${kinds[source]}`;
  const whole: Record<string, string> = {
    path: 'the page address',
    body: 'the form or data that was sent',
    filename: 'the file name',
    file: 'the uploaded file',
    response: 'the answer of the application',
  };
  return whole[source] ?? 'the request';
}

type Rule = { id: string; name: string; detector?: string | null };

const builtIn: [start: string, title: string][] = [
  ['access-country', 'Country not allowed'],
  ['access-asn', 'Network not allowed'],
  ['access-allow', 'Not on the allow list'],
  ['access-', 'IP on the deny list'],
  ['rate:', 'Too many requests'],
  ['login:', 'Too many sign-in attempts'],
  ['bot:', 'Bot'],
  ['threat-', 'Known bad address'],
  ['limit', 'Request too large'],
  ['graphql', 'GraphQL limit'],
  ['grpc', 'Unknown gRPC method'],
  ['openapi', 'Not on the API list'],
];

/** What a rule finds, in words that people know. Its id when nothing else is known. */
export function ruleTitle(id: string, rules: Rule[] = []): string {
  const rule = rules.find((item) => item.id === id);
  if (rule) return detectorNames[rule.detector as keyof typeof detectorNames] ?? rule.name;
  return builtIn.find(([start]) => id.startsWith(start))?.[1] ?? id;
}

const looks: Record<string, string> = {
  [detectorNames.sql_injection]: 'a command for the database',
  [detectorNames.xss]: 'a script that would run in the browser of others',
  [detectorNames.command_injection]: 'a command for the server',
  [detectorNames.path_traversal]: 'a way to files outside the website',
  [detectorNames.ssrf]: 'an address inside your own network',
  [detectorNames.webshell]: 'a program that takes over the server',
  [detectorNames.xxe]: 'XML that reads files of the server',
  [detectorNames.ldap_injection]: 'a command for the user directory',
  [detectorNames.xpath_injection]: 'a command for an XML query',
  [detectorNames.crlf]: 'extra lines for the answer of the server',
};

/** What a match looks like to the rule, by its title. */
export const looksLike = (title: string) => looks[title] ?? 'an attack';

/** These are settings and not rules, so an exception cannot help. */
export function settingOf(rule: string, app: string): { text: string; path: string } | undefined {
  const page = `/apps/${app}`;
  if (rule.startsWith('access-')) return { text: 'Open IPs and countries', path: '/protection/access' };
  if (/^(rate|login):/.test(rule)) return { text: 'Change the limits', path: `${page}/limits` };
  if (rule.startsWith('bot:')) return { text: 'Change bot protection', path: `${page}/bot` };
  if (rule === 'limit') return { text: 'Change the size limits', path: `${page}/detection` };
  return undefined;
}

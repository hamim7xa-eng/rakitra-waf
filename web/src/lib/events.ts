// SPDX-License-Identifier: AGPL-3.0-only
import { detectorNames } from './rules';
import { t } from './i18n';
import { said } from './server-text';

/** `body:note` as words. The server has the same in its explanations. */
export function placeText(location: string): string {
  const [source = '', ...rest] = location.split(':');
  const name = rest.join(':');
  const named: Record<string, string> = {
    query: t('the “{name}” parameter', { name }),
    body: t('the “{name}” field', { name }),
    header: t('the “{name}” header', { name }),
    cookie: t('the “{name}” cookie', { name }),
  };
  if (name && named[source]) return named[source];
  const whole: Record<string, string> = {
    path: t('the page address'),
    body: t('the form or data that was sent'),
    filename: t('the file name'),
    file: t('the uploaded file'),
    response: t('the answer of the application'),
  };
  return whole[source] ?? t('the request');
}

type Rule = { id: string; name: string; detector?: string | null };

const builtIn: [start: string, title: string][] = [
  ['access-country', t('Country not allowed')],
  ['access-asn', t('Network not allowed')],
  ['access-allow', t('Not on the allow list')],
  ['access-', t('IP on the deny list')],
  ['rate:', t('Too many requests')],
  ['login:', t('Too many sign-in attempts')],
  ['bot:', t('Bot')],
  ['threat-', t('Known bad address')],
  ['limit', t('Request too large')],
  ['graphql', t('GraphQL limit')],
  ['grpc', t('Unknown gRPC method')],
  ['openapi', t('Not on the API list')],
];

/** What a rule finds, in words that people know. Its id when nothing else is known. */
export function ruleTitle(id: string, rules: Rule[] = []): string {
  const rule = rules.find((item) => item.id === id);
  if (rule) return detectorNames[rule.detector as keyof typeof detectorNames] ?? said(rule.name);
  return builtIn.find(([start]) => id.startsWith(start))?.[1] ?? id;
}

const looks: Record<string, string> = {
  [detectorNames.sql_injection]: t('a command for the database'),
  [detectorNames.xss]: t('a script that would run in the browser of others'),
  [detectorNames.command_injection]: t('a command for the server'),
  [detectorNames.path_traversal]: t('a way to files outside the website'),
  [detectorNames.ssrf]: t('an address inside your own network'),
  [detectorNames.webshell]: t('a program that takes over the server'),
  [detectorNames.xxe]: t('XML that reads files of the server'),
  [detectorNames.ldap_injection]: t('a command for the user directory'),
  [detectorNames.xpath_injection]: t('a command for an XML query'),
  [detectorNames.crlf]: t('extra lines for the answer of the server'),
};

/** What a match looks like to the rule, by its title. */
export const looksLike = (title: string) => looks[title] ?? t('an attack');

/** These are settings and not rules, so an exception cannot help. */
export function settingOf(rule: string, app: string): { text: string; path: string } | undefined {
  const page = `/apps/${app}`;
  if (rule.startsWith('access-')) return { text: t('Open IPs and countries'), path: '/protection/access' };
  if (/^(rate|login):/.test(rule)) return { text: t('Change the limits'), path: `${page}/limits` };
  if (rule.startsWith('bot:')) return { text: t('Change bot protection'), path: `${page}/bot` };
  if (rule === 'limit') return { text: t('Change the size limits'), path: `${page}/detection` };
  return undefined;
}

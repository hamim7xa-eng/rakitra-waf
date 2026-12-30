// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';
import { language, n, reportLanguage, t, zoneName } from './i18n';
import { formatNumber } from './format';

/** The stages of an attack, in their order. `other` has no place in it. */
export const chain = [
  { id: 'probe', name: t('Looking around') },
  { id: 'sign_in', name: t('Trying to sign in') },
  { id: 'exploit', name: t('Attacking') },
  { id: 'plant', name: t('Planting a program') },
  { id: 'leak', name: t('Leaking data') },
];

export const stageName = (id: string) => chain.find((stage) => stage.id === id)?.name ?? t('Other');

export const incidentPath = (id: string) =>
  `/activity/incidents/${encodeURIComponent(id.toUpperCase())}`;

/** `12 requests, 3 not blocked` */
export function counted({ events, not_blocked }: Pick<Schemas['IncidentStage'], 'events' | 'not_blocked'>) {
  if (not_blocked === 0) return n(events, '1 request, blocked', '{count} requests, all blocked');
  if (not_blocked === events) {
    return n(events, '1 request, not blocked', '{count} requests, not blocked');
  }
  const open = formatNumber(not_blocked);
  return n(events, '1 request, {open} not blocked', '{count} requests, {open} not blocked', { open });
}

/** Where the server makes a report, in the language for reports and with the times of the reader. */
export function reportPath(id: string, format: string): string {
  const options = new URLSearchParams({ format, time_zone: zoneName, language: reportLanguage() });
  return `/api/v1/incidents/${encodeURIComponent(id)}/report?${options}`;
}

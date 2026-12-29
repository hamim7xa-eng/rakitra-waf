// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';

/** The stages of an attack, in their order. `other` has no place in it. */
export const chain = [
  { id: 'probe', name: 'Looking around' },
  { id: 'sign_in', name: 'Trying to sign in' },
  { id: 'exploit', name: 'Attacking' },
  { id: 'plant', name: 'Planting a program' },
  { id: 'leak', name: 'Leaking data' },
];

export const stageName = (id: string) => chain.find((stage) => stage.id === id)?.name ?? 'Other';

export const incidentPath = (id: string) =>
  `/activity/incidents/${encodeURIComponent(id.toUpperCase())}`;

/** `12 requests, 3 not blocked` */
export function counted({ events, not_blocked }: Pick<Schemas['IncidentStage'], 'events' | 'not_blocked'>) {
  const requests = `${events} ${events === 1 ? 'request' : 'requests'}`;
  if (not_blocked === 0) return `${requests}, ${events === 1 ? '' : 'all '}blocked`;
  return `${requests}, ${not_blocked === events ? '' : `${not_blocked} `}not blocked`;
}

/** Where the server makes a report, with times for the place of the reader. */
export function reportPath(id: string, format: string): string {
  const offset = -new Date().getTimezoneOffset();
  return `/api/v1/incidents/${encodeURIComponent(id)}/report?format=${format}&utc_offset=${offset}`;
}

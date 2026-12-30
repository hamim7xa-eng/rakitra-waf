// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from '../src/lib/api/client';
import type { Statistics } from '../src/lib/statistics';

const quarter = 15 * 60 * 1000;
const since = Date.UTC(2026, 11, 27);
const latency = { p50: 0.9, p95: 2, p99: 3.12 };
const point = (n: number, requests: number, blocked: number) => ({
  time: since + n * quarter,
  requests,
  blocked,
  flagged: 0,
  client_errors: 0,
  server_errors: 0,
});
const totals = {
  requests: 1_200_000,
  blocked: 3421,
  flagged: 210,
  client_errors: 12,
  server_errors: 3,
  inspection: latency,
  total: { p50: 20, p95: 80, p99: 140 },
};

const counted = (name: string, requests: number, blocked = 0) => ({ name, requests, blocked });

export const audience: Schemas['Audience'] = {
  since,
  country_database: true,
  addresses: 381,
  visitors: 640,
  attackers: 31,
  countries: [counted('ID', 700, 10), counted('', 200), counted('SG', 100, 90)],
  statuses: [counted('200', 900), counted('403', 100, 100)],
  browsers: [counted('Chrome', 800)],
  systems: [counted('Windows', 800)],
  referrers: [],
  pages: [{ app: 'shop', path: '/products', requests: 500 }],
};

export const statistics: Statistics = {
  since,
  // The last point is not over yet.
  until: since + 2.5 * quarter,
  step: quarter,
  totals,
  previous: { ...totals, requests: 1_000_000 },
  series: [point(0, 500, 5), point(1, 800, 9), point(2, 10, 0)],
  apps: [{ app: 'shop', requests: 1_200_000, blocked: 3421, flagged: 210 }],
  categories: [{ name: 'sql_injection', events: 1890, blocked: 1800 }],
  countries: [{ name: 'ID', events: 40, blocked: 40 }],
  clients: [{ ip: '203.0.113.9', country: 'ID', asn: 7713, events: 30, blocked: 30 }],
  paths: [{ app: 'shop', path: '/search', events: 25, blocked: 25 }],
  rules: [{ id: 'sqli-001', name: 'SQL injection', events: 1890, blocked: 1800, mistakes: 1 }],
};

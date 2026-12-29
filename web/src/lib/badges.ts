// SPDX-License-Identifier: AGPL-3.0-only
/** A status always has a symbol and a text, not only a color (UI-03). */
const [good, attention, bad, neutral, note] = [
  'text-success',
  'text-warning',
  'text-danger',
  'text-muted-foreground',
  'text-info',
];

export const badges = {
  block: { symbol: '●', text: 'Protect', color: good },
  detect: { symbol: '◐', text: 'Detect', color: attention },
  off: { symbol: '○', text: 'Disabled', color: neutral },
  offline: { symbol: '✕', text: 'Offline', color: bad },
  blocked: { symbol: '⊘', text: 'Blocked', color: bad },
  flagged: { symbol: '⚑', text: 'Flagged', color: attention },
  active: { symbol: '●', text: 'Active', color: good },
  reset: { symbol: '◐', text: 'Waiting for new password', color: attention },
  disabled: { symbol: '○', text: 'Disabled', color: neutral },
  expired: { symbol: '○', text: 'Expired', color: neutral },
  revoked: { symbol: '○', text: 'Revoked', color: neutral },
  succeeded: { symbol: '✓', text: 'Succeeded', color: good },
  refused: { symbol: '✕', text: 'Refused', color: attention },
  denied: { symbol: '⊘', text: 'Not permitted', color: bad },
  critical: { symbol: '✕', text: 'Critical', color: bad },
  high: { symbol: '▲', text: 'High', color: bad },
  medium: { symbol: '⚠', text: 'Medium', color: attention },
  low: { symbol: '○', text: 'Low', color: neutral },
  info: { symbol: 'ℹ', text: 'Info', color: note },
  ok: { symbol: '✓', text: 'Passed', color: good },
  ready: { symbol: '✓', text: 'Ready to block', color: good },
  review: { symbol: '⚑', text: 'Needs review', color: attention },
  waiting: { symbol: '◐', text: 'Collecting data', color: neutral },
  spike: { symbol: '⚠', text: 'Block spike', color: attention },
  upstream: { symbol: '✕', text: 'Upstream down', color: bad },
  recovered: { symbol: '✓', text: 'Recovered', color: good },
  certificate: { symbol: '⚠', text: 'Certificate', color: attention },
};

export type BadgeName = keyof typeof badges;

/** Values the server may add later are shown as neutral information. */
export const badge = (name: string): BadgeName => (name in badges ? (name as BadgeName) : 'info');

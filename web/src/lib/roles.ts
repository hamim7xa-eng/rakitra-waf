// SPDX-License-Identifier: AGPL-3.0-only
import Crown from '@lucide/svelte/icons/crown';
import Eye from '@lucide/svelte/icons/eye';
import Wrench from '@lucide/svelte/icons/wrench';

/** What each role is for. The server decides what it may do, see `access.rs`. */
export const roles = {
  viewer: {
    icon: Eye,
    title: 'Viewer',
    text: 'Looks at applications, events, and statistics. Cannot change anything.',
  },
  operator: {
    icon: Wrench,
    title: 'Operator',
    text: 'Handles daily work: decides about blocked visitors, makes exceptions, blocks IPs, and turns protection on or off.',
  },
  admin: {
    icon: Crown,
    title: 'Admin',
    text: 'Can do everything, also change rules and settings, and manage people.',
  },
} as const;

export type Role = keyof typeof roles;
export const isRole = (name: string | null | undefined): name is Role => !!name && name in roles;

/** `Budi Santoso` becomes `BS`. What is between brackets is not part of the name. */
export const initials = (name: string) => {
  const words = name.replace(/\(.*/, '').split(/[\s@._-]+/).filter(Boolean);
  return words
    .slice(0, 2)
    .map((word) => [...word][0]!.toUpperCase())
    .join('');
};

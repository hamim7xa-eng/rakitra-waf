// SPDX-License-Identifier: AGPL-3.0-only
import { render } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { badges, type BadgeName } from '$lib/badges';
import Badge from '$lib/components/ui/badge.svelte';

test('a status has a symbol and a word, and not only a color', () => {
  for (const name of Object.keys(badges) as BadgeName[]) {
    const { container, unmount } = render(Badge, { name });
    expect(container.textContent?.trim()).toMatch(/^\S\s+\p{L}{2,}/u);
    unmount();
  }
  // The same color never says two things with the same words.
  const looks = Object.values(badges).map(({ symbol, text, color }) => `${symbol} ${text} ${color}`);
  const words = Object.values(badges).map(({ symbol, text }) => `${symbol} ${text}`);
  expect(new Set(words).size).toBe(new Set(looks).size);
});

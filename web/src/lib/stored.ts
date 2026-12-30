// SPDX-License-Identifier: AGPL-3.0-only
/** Choices of this person in this browser. */
export const stored = {
  get(name: string): string | undefined {
    try {
      return localStorage.getItem(name) ?? undefined;
    } catch {
      // Storage may be blocked; a choice then lasts until the page is reloaded.
      return undefined;
    }
  },
  /** Without a value, the choice is forgotten. Returns whether it worked. */
  set(name: string, value: string | undefined): boolean {
    try {
      if (value === undefined) localStorage.removeItem(name);
      else localStorage.setItem(name, value);
      return true;
    } catch {
      return false;
    }
  },
};

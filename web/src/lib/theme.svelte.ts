// SPDX-License-Identifier: AGPL-3.0-only
export type Theme = 'light' | 'dark' | 'system';

export const themeNames: Record<Theme, string> = {
  system: 'Follow system',
  light: 'Light',
  dark: 'Dark',
};

const system = matchMedia('(prefers-color-scheme: dark)');

function stored(): Theme {
  try {
    const value = localStorage.getItem('theme');
    if (value === 'light' || value === 'dark') return value;
  } catch {
    // Storage may be blocked; the choice then lasts until the page is reloaded.
  }
  return 'system';
}

class ThemeState {
  current = $state<Theme>(stored());

  constructor() {
    system.addEventListener('change', () => this.apply());
  }

  next() {
    const order: Theme[] = ['system', 'light', 'dark'];
    this.current = order[(order.indexOf(this.current) + 1) % order.length] ?? 'system';
    try {
      localStorage.setItem('theme', this.current);
    } catch {
      // See stored().
    }
    this.apply();
  }

  private apply() {
    const dark = this.current === 'dark' || (this.current === 'system' && system.matches);
    document.documentElement.classList.toggle('dark', dark);
  }
}

export const theme = new ThemeState();

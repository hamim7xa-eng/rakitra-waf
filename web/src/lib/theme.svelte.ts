// SPDX-License-Identifier: AGPL-3.0-only
import { t } from './i18n';
import { stored } from './stored';

export type Theme = 'light' | 'dark' | 'system';

export const themeNames: Record<Theme, string> = {
  system: t('Follow system'),
  light: t('Light'),
  dark: t('Dark'),
};

const system = matchMedia('(prefers-color-scheme: dark)');

function chosen(): Theme {
  const value = stored.get('theme');
  return value === 'light' || value === 'dark' ? value : 'system';
}

class ThemeState {
  current = $state<Theme>(chosen());

  constructor() {
    system.addEventListener('change', () => this.apply());
  }

  next() {
    const order: Theme[] = ['system', 'light', 'dark'];
    this.current = order[(order.indexOf(this.current) + 1) % order.length] ?? 'system';
    stored.set('theme', this.current);
    this.apply();
  }

  private apply() {
    const dark = this.current === 'dark' || (this.current === 'system' && system.matches);
    document.documentElement.classList.toggle('dark', dark);
  }
}

export const theme = new ThemeState();

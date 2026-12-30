// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, message, onSessionEnd, Refused, type Schemas } from './api/client';
import { t } from './i18n';

export const roleNames: Record<string, string> = {
  viewer: t('Viewer'),
  operator: t('Operator'),
  admin: t('Admin'),
};

class Session {
  state = $state<'loading' | 'failed' | 'setup' | 'login' | 'ready'>('loading');
  me = $state.raw<Schemas['Identity']>();
  /** Whether someone was logged in on this page before. */
  ended = $state(false);
  error = $state('');

  constructor() {
    onSessionEnd(() => {
      if (this.state !== 'ready') return;
      this.me = undefined;
      this.ended = true;
      this.state = 'login';
    });
  }

  load = async () => {
    try {
      this.me = await ask(api.GET('/api/v1/auth/me'));
      this.ended = false;
      this.state = 'ready';
    } catch (error) {
      if (error instanceof Refused && error.status === 401) return this.findStart();
      this.fail(error);
    }
  };

  private async findStart() {
    try {
      const { needed } = await ask(api.GET('/api/v1/auth/setup'));
      this.state = needed ? 'setup' : 'login';
    } catch (error) {
      this.fail(error);
    }
  }

  private fail(error: unknown) {
    this.error = message(error);
    this.state = 'failed';
  }

  /** Throws when the session could not be ended. */
  logout = async () => {
    await ask(api.POST('/api/v1/auth/logout'));
    this.me = undefined;
    this.ended = false;
    this.state = 'login';
  };

  /** The server decides. This only avoids buttons that would be refused. */
  can = (scope: string): boolean => this.me?.scopes.includes(scope) ?? false;
}

export const session = new Session();

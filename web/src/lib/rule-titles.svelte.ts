// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, type Schemas } from './api/client';
import { ruleTitle } from './events';
import { session } from './session.svelte';
import { nameLocale } from './i18n';
import { said } from './server-text';

/** Names for the ids of rules. Pages work without them, for people who may not see rules. */
export class RuleTitles {
  private rules = $state.raw<Schemas['RuleSummary'][]>([]);

  constructor() {
    if (session.can('rules:read')) void this.load();
  }

  private async load() {
    try {
      this.rules = await ask(api.GET('/api/v1/rules'));
    } catch {
      // The ids are shown instead.
    }
  }

  of = (id: string) => ruleTitle(id, this.rules);
  /** With the name that a rule had back then, when it is known. */
  named = (id: string, name?: string | null) => (name ? said(name) : this.of(id));
  /** `SQL injection and XSS` */
  all = (ids: string[]) =>
    new Intl.ListFormat(nameLocale).format(new Set(ids.map((id) => this.of(id))));
}

// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, type Schemas } from './api/client';
import { findingPage } from './doctor';
import { session } from './session.svelte';
import { t } from './i18n';

export type Provider = Schemas['AdvisorProvider'];

/** Whether the Advisor can be asked. Many cards need to know it, so it is loaded once for all. */
class Advisor {
  private known = $state.raw<{ who?: Schemas['Identity']; state: Schemas['AdvisorState'] }>();
  private loading?: Promise<void>;

  /** Nothing while it is not known, or known about someone else. */
  get state(): Schemas['AdvisorState'] | undefined {
    return this.known?.who === session.me ? this.known?.state : undefined;
  }

  /** Something that did not load only means that there is no button. */
  load = () => {
    this.loading ??= this.refresh().finally(() => (this.loading = undefined));
    return this.loading;
  };

  private async refresh() {
    const who = session.me;
    try {
      this.known = { who, state: await ask(api.GET('/api/v1/advisor')) };
    } catch {
      this.known = undefined;
    }
  }
}

export const advisor = new Advisor();

export const verdicts: Record<string, string> = {
  attack: t('Probably an attack'),
  visitor: t('Probably a real visitor'),
  unsure: t('Not sure'),
  ready: t('It can start to block'),
  wait: t('Better wait'),
};

type Task = Schemas['AdviceTask'];

/** Where something can be done. */
export function taskPath(step: string, task: Task, can: (scope: string) => boolean): string {
  const app = task.apps.length === 1 ? task.apps[0] : undefined;
  if (step === 'open_mistakes') return '/activity/false-positive';
  if (step === 'open_readiness') return '/protection/readiness';
  if (step === 'open_app' && app) return `/apps/${encodeURIComponent(app)}`;
  const page = app && can('config:read') ? findingPage(task.finding ?? '', app) : undefined;
  return page ?? '/server';
}

/** What a step means, and the button that opens it. The server only names steps that fit. */
export const stepTexts: Record<string, { text: string; button?: string }> = {
  let_through: { text: t('Let this value through on this page'), button: t('Open the form') },
  mark_attack: { text: t('Mark it as an attack'), button: t('Go to the answer') },
  block_ip: { text: t('Block this visitor'), button: t('Open the form') },
  open_setting: { text: t('Look at the setting that stopped it'), button: t('Open the setting') },
  ask_visitor: { text: t('Ask the visitor for the ID on the block page') },
  do_nothing: { text: t('Leave it as it is') },
  start_block: { text: t('Let it start to block'), button: t('Start') },
  check_mistakes: { text: t('Look at the possible mistakes'), button: t('Open') },
  try_replay: { text: t('Try it with recorded requests'), button: t('Try it') },
  keep_recording: { text: t('Let it record longer') },
};

// SPDX-License-Identifier: AGPL-3.0-only
import { api, ask, type Schemas } from './api/client';
import { findingPage } from './doctor';
import { session } from './session.svelte';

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
  attack: 'Probably an attack',
  visitor: 'Probably a real visitor',
  unsure: 'Not sure',
  ready: 'It can start to block',
  wait: 'Better wait',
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
  let_through: { text: 'Let this value through on this page', button: 'Open the form' },
  mark_attack: { text: 'Mark it as an attack', button: 'Go to the answer' },
  block_ip: { text: 'Block this visitor', button: 'Open the form' },
  open_setting: { text: 'Look at the setting that stopped it', button: 'Open the setting' },
  ask_visitor: { text: 'Ask the visitor for the ID on the block page' },
  do_nothing: { text: 'Leave it as it is' },
  start_block: { text: 'Let it start to block', button: 'Start' },
  check_mistakes: { text: 'Look at the possible mistakes', button: 'Open' },
  try_replay: { text: 'Try it with recorded requests', button: 'Try it' },
  keep_recording: { text: 'Let it record longer' },
};

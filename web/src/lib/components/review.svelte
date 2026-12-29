<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Shows what a change to the configuration does, before anything changes. -->
<script module lang="ts">
  import type { Schemas } from '$lib/api/client';

  export type Send = (step: {
    dry_run: boolean;
    accept_loosening: boolean;
  }) => Promise<Schemas['Plan']>;
</script>

<script lang="ts">
  import { message } from '$lib/api/client';
  import Diff from '$lib/components/diff.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber } from '$lib/format';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = {
    title: string;
    /** The answer of `send` with `dry_run`. */
    plan: Schemas['Plan'];
    send: Send;
    /** Tries the change on recorded requests. */
    impact?: () => Promise<Schemas['Replay']>;
    /** What to know about that. */
    impactNote?: string;
    /** What to agree to, when it is something else than weaker protection. */
    consent?: { title: string; accept: string };
    onclose: () => void;
    ondone: (text: string) => void | Promise<void>;
  };
  let {
    title,
    plan,
    send,
    impact,
    impactNote,
    consent = {
      title: t('Protection is being weakened:'),
      accept: t('I accept this weaker protection'),
    },
    onclose,
    ondone,
  }: Props = $props();
  let accepted = $state(false);
  let busy = $state(false);
  let error = $state('');
  let replay = $state.raw<Schemas['Replay']>();

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const tryOut = () =>
    attempt(async () => {
      replay = await impact?.();
    });

  const confirm = () =>
    attempt(async () => {
      const result = await send({ dry_run: false, accept_loosening: accepted });
      await ondone([t('Version {version} is active.', { version: result.version }), ...result.warnings.map(said)].join(' '));
      onclose();
    });
</script>

<Dialog {title} {onclose} drawer>
  <div class="space-y-4">
    {#if plan.diff}
      <p class="text-muted-foreground">
        {t('These lines change in the configuration. Nothing happens until you choose Apply, and you can go back to an earlier version later.')}
      </p>
      <Diff text={plan.diff} />
    {:else}
      <p>{t('Nothing differs from the active configuration.')}</p>
    {/if}
    {#if plan.loosened.length}
      <Notice kind="warning">
        <p class="font-semibold">{consent.title}</p>
        <ul class="list-disc pl-5">
          {#each plan.loosened as line (line)}<li>{said(line)}</li>{/each}
        </ul>
        <label class="mt-2 flex items-center gap-2">
          <input type="checkbox" bind:checked={accepted} />
          {consent.accept}
        </label>
      </Notice>
    {/if}
    {#each plan.warnings as line (line)}<Notice kind="warning">{said(line)}</Notice>{/each}
    {#if replay}
      <div role="status" class="rounded-card border p-3">
        {#if replay.examined === 0}
          {t('No requests were recorded in the last 24 hours.')}
        {:else}
          <p>
            {t('Out of {examined} requests recorded in the last 24 hours: {newly_blocked} would be newly blocked, {newly_allowed} would get through, {newly_flagged} would be newly flagged. {impactNote}', { examined: formatNumber(replay.examined), newly_blocked: formatNumber(replay.newly_blocked), newly_allowed: formatNumber(replay.newly_allowed), newly_flagged: formatNumber(replay.newly_flagged), impactNote })}
          </p>
          {#if replay.samples.length}
            <ul class="mt-2 max-h-48 space-y-1 overflow-y-auto">
              {#each replay.samples as sample, index (index)}
                <li class="wrap-anywhere">
                  {sample.change === 'blocked' ? '⊘ Blocked' : '✓ Allowed'}: {sample.app}
                  <span class="font-mono text-xs/4">{sample.method} {sample.path}</span>
                </li>
              {/each}
            </ul>
          {/if}
          {#if replay.allowed_attacks}
            <p class="text-danger">
              {t('✕ {allowed_attacks} of them were marked as attacks.', { allowed_attacks: formatNumber(replay.allowed_attacks) })}
            </p>
          {/if}
        {/if}
      </div>
    {/if}
    {#if error}
      <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
    {/if}
    <div class="flex flex-wrap justify-end gap-2">
      {#if impact && plan.diff}
        <Button variant="outline" class="mr-auto" disabled={busy} onclick={tryOut}>
          {t('Preview impact')}
        </Button>
      {/if}
      <Button variant="outline" onclick={onclose}>{t('Cancel')}</Button>
      <Button
        disabled={busy || !plan.diff || (plan.loosened.length > 0 && !accepted)}
        onclick={confirm}>{t('Apply')}</Button
      >
    </div>
  </div>
</Dialog>

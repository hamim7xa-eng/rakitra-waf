<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What a change of the lists does. -->
<script lang="ts">
  import { sentence } from '$lib/api/client';
  import { lists, valueText } from '$lib/access';
  import type { Schemas } from '$lib/api/client';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber } from '$lib/format';
  import { n, t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';
  import { said } from '$lib/server-text';

  let { plan }: { plan: Schemas['AccessPlan'] } = $props();
  const SHOWN = 20;
  const { entries, impact, warnings } = $derived(plan);
</script>

<ul class="max-h-48 space-y-1 overflow-y-auto">
  {#each entries.slice(0, SHOWN) as entry, index (index)}
    <li class="wrap-anywhere">
      <span class={lists[entry.list]?.color}>
        <span aria-hidden="true">{lists[entry.list]?.symbol}</span>
        {lists[entry.list]?.text}:</span>
      <Say text={entry.app ? t('<b>{value}</b>, for {app}') : t('<b>{value}</b>, for all applications')} values={{ value: valueText(entry), app: entry.app }} />
      {#if entry.reason}<span class="text-muted-foreground">({entry.reason})</span>{/if}
    </li>
  {/each}
</ul>
{#if entries.length > SHOWN}<p>{t('and {value} more.', { value: formatNumber(entries.length - SHOWN) })}</p>{/if}
{#each warnings as warning (warning)}<Notice kind="warning">{sentence(said(warning))}</Notice>{/each}
{#if impact}
  <div class="rounded-card border bg-background p-4">
    {#if impact.examined === 0}
      {t('No requests were recorded in the last 7 days, so the effect is not known.')}
    {:else}
      <p class="font-semibold">
        {#if impact.newly_blocked}
          {n(impact.newly_blocked, '1 more request would be blocked', '{count} more requests would be blocked')}
        {:else if impact.newly_allowed}
          {n(impact.newly_allowed, '1 more request would get through', '{count} more requests would get through')}
        {:else}{t('Nothing changes for the requests so far')}{/if}
      </p>
      <p class="text-muted-foreground">
        {t('Out of {count} recorded in the last 7 days.', { count: formatNumber(impact.examined) })}
        {#if impact.newly_blocked && impact.newly_allowed}
          {t('{count} would get through that were blocked.', { count: formatNumber(impact.newly_allowed) })}
        {/if}
      </p>
    {/if}
  </div>
{/if}

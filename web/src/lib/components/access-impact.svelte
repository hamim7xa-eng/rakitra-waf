<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What a change of the lists does. -->
<script lang="ts">
  import { lists, valueText } from '$lib/access';
  import type { Schemas } from '$lib/api/client';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber } from '$lib/format';

  let { plan }: { plan: Schemas['AccessPlan'] } = $props();
  const SHOWN = 20;
  const { entries, impact, warnings } = $derived(plan);
</script>

<ul class="max-h-48 space-y-1 overflow-y-auto">
  {#each entries.slice(0, SHOWN) as entry, index (index)}
    <li class="wrap-anywhere">
      <span class={lists[entry.list]?.color}>
        <span aria-hidden="true">{lists[entry.list]?.symbol}</span>
        {lists[entry.list]?.text}:</span
      >
      <strong>{valueText(entry)}</strong>, for {entry.app ?? 'all applications'}
      {#if entry.reason}<span class="text-muted-foreground">({entry.reason})</span>{/if}
    </li>
  {/each}
</ul>
{#if entries.length > SHOWN}<p>and {formatNumber(entries.length - SHOWN)} more.</p>{/if}
{#each warnings as warning (warning)}<Notice kind="warning">{warning.charAt(0).toUpperCase() + warning.slice(1)}.</Notice>{/each}
{#if impact}
  <div class="rounded-card border bg-background p-4">
    {#if impact.examined === 0}
      No requests were recorded in the last 7 days, so the effect is not known.
    {:else}
      <p class="font-semibold">
        {#if impact.newly_blocked}
          {formatNumber(impact.newly_blocked)} more
          {impact.newly_blocked === 1 ? 'request' : 'requests'} would be blocked
        {:else if impact.newly_allowed}
          {formatNumber(impact.newly_allowed)} more
          {impact.newly_allowed === 1 ? 'request' : 'requests'} would get through
        {:else}Nothing changes for the requests so far{/if}
      </p>
      <p class="text-muted-foreground">
        Out of {formatNumber(impact.examined)} recorded in the last 7 days.
        {#if impact.newly_blocked && impact.newly_allowed}
          {formatNumber(impact.newly_allowed)} would get through that were blocked.
        {/if}
      </p>
    {/if}
  </div>
{/if}

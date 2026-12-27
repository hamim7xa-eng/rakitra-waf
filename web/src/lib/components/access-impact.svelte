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

<ul class="space-y-1">
  {#each entries.slice(0, SHOWN) as entry, index (index)}
    <li class="wrap-anywhere">
      {lists[entry.list]?.text} <strong>{valueText(entry)}</strong> in {entry.app ?? 'all applications'}
      <span class="text-muted-foreground">({entry.reason})</span>
    </li>
  {/each}
</ul>
{#if entries.length > SHOWN}<p>and {formatNumber(entries.length - SHOWN)} more.</p>{/if}
{#each warnings as warning (warning)}<Notice kind="warning">{warning}.</Notice>{/each}
{#if impact}
  <p class="rounded-card border p-3">
    {#if impact.examined === 0}
      No requests were recorded in the last 7 days, so the impact cannot be estimated.
    {:else}
      Out of {formatNumber(impact.examined)} requests recorded in the last 7 days:
      {formatNumber(impact.newly_blocked)} would be refused,
      {formatNumber(impact.newly_allowed)} would get through,
      {formatNumber(impact.newly_flagged)} would only be flagged.
    {/if}
  </p>
{/if}

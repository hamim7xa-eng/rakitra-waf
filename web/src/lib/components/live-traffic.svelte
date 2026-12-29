<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Requests in each of the last 60 seconds. -->
<script lang="ts">
  import Card from '$lib/components/ui/card.svelte';
  import { formatNumber } from '$lib/format';
  import type { Live } from '$lib/live.svelte';
  import { roundUp } from '$lib/statistics';

  let { live }: { live: Live } = $props();
  const newest = $derived(live.pulses.at(-1));
  const peak = $derived(Math.max(0, ...live.pulses.map((pulse) => pulse.requests)));
  const top = $derived(roundUp(peak));
</script>

<Card class="min-w-0">
  <div class="flex items-baseline justify-between gap-3">
    <h2 class="font-semibold">Right now</h2>
    <span class="flex items-center gap-2 text-xs/4 text-muted-foreground" role="status">
      <span class={['size-2 rounded-full', live.connected ? 'bg-success' : 'bg-border']}></span>
      {live.connected ? 'Live' : 'Connecting…'}
    </span>
  </div>
  <p class="mt-2">
    <span class="text-page-title font-semibold tabular-nums">{formatNumber(newest?.requests ?? 0)}</span>
    <span class="text-muted-foreground">requests/s · {formatNumber(newest?.blocked ?? 0)} blocked</span>
  </p>
  <div class="mt-3 flex h-20 items-end gap-0.5 border-b" aria-hidden="true">
    {#each live.pulses as pulse (pulse.time)}
      <span
        class="h-full flex-1 origin-bottom rounded-t-xs bg-(--series-1)"
        style:transform="scaleY({pulse.requests / top})"
        title="{formatNumber(pulse.requests)} at {new Date(pulse.time).toLocaleTimeString('en-GB')}"
      ></span>
    {/each}
  </div>
  <p class="mt-2 flex justify-between text-xs/4 text-muted-foreground">
    <span>Last minute</span><span>Peak {formatNumber(peak)}/s</span>
  </p>
</Card>

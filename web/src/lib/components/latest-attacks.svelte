<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import { formatExact } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { countryName } from '$lib/statistics';

  let { events }: { events: Schemas['Event'][] } = $props();
  const time = new Intl.DateTimeFormat('en-GB', { timeStyle: 'medium' });
</script>

<Card class="min-w-0 flex-1">
  <div class="mb-3 flex items-baseline justify-between gap-3">
    <h2 class="font-semibold">Latest attacks</h2>
    <a href="/activity" class="link" onclick={router.follow}>View all</a>
  </div>
  <ul class="divide-y">
    {#each events as event (event.number)}
      <li class="event py-2.5 first:pt-0 last:pb-0">
        <div class="flex items-center gap-3">
          <Badge name={badge(event.action)} />
          <span class="min-w-0 flex-1 truncate text-right text-xs/4 text-muted-foreground">
            {event.country ? countryName(event.country) : event.client}
          </span>
          <time
            class="text-xs/4 text-muted-foreground tabular-nums"
            datetime={new Date(event.time).toISOString()}
            title={formatExact(event.time)}>{time.format(event.time)}</time
          >
        </div>
        <p class="mt-1 truncate font-mono text-xs/4" title={event.path}>{event.method} {event.path}</p>
      </li>
    {:else}
      <li class="text-muted-foreground">Nothing in the last 24 hours.</li>
    {/each}
  </ul>
</Card>

<style>
  @media (prefers-reduced-motion: no-preference) {
    .event {
      animation: appear 0.4s cubic-bezier(0.2, 0.8, 0.2, 1);
    }
  }
  /* Never starts invisible: under heavy attack every row is new at once. */
  @keyframes appear {
    from {
      opacity: 0.6;
      transform: translateY(-4px);
    }
  }
</style>

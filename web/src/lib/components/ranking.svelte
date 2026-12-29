<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What occurs most, with a bar for each count. -->
<script lang="ts">
  import Card from '$lib/components/ui/card.svelte';
  import { formatNumber } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { t } from '$lib/i18n';

  type Item = { key: string; name: string; note?: string; count: number; path?: string };
  type Props = {
    title: string;
    items: Item[];
    code?: boolean;
    /** `1` for all requests, `2` for attacks. */
    series?: 1 | 2;
    empty?: string;
  };
  let {
    title,
    items,
    code = false,
    series = 2,
    empty = t('Nothing in this period.'),
  }: Props = $props();
  const most = $derived(Math.max(1, ...items.map((item) => item.count)));
</script>

<Card class="min-w-0" style="--series: var(--series-{series})">
  <h2 class="mb-4 text-section-title font-semibold">{title}</h2>
  <ul class="space-y-3">
    {#each items as item (item.key)}
      <li>
        <div class="flex items-baseline gap-3">
          <span class={['min-w-0 flex-1 wrap-anywhere', code && 'font-mono']}>
            {#if item.path}
              <a href={item.path} class="link" onclick={router.follow}>{item.name}</a>
            {:else}{item.name}{/if}
            {#if item.note}<span class="font-sans text-muted-foreground">· {item.note}</span>{/if}
          </span>
          <span class="tabular-nums">{formatNumber(item.count)}</span>
        </div>
        <div class="mt-1 h-1.5 overflow-hidden rounded-full bg-border/60" aria-hidden="true">
          <div
            class="h-full min-w-1 rounded-full bg-(--series)"
            style:width="{(item.count / most) * 100}%"
          ></div>
        </div>
      </li>
    {:else}
      <li class="text-muted-foreground">{empty}</li>
    {/each}
  </ul>
</Card>

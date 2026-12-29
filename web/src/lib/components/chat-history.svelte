<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Conversations of this person, by day. -->
<script lang="ts">
  import SquarePen from '@lucide/svelte/icons/square-pen';
  import Trash from '@lucide/svelte/icons/trash-2';
  import type { Schemas } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import { formatAway, formatExact } from '$lib/format';
  import { cn } from '$lib/utils';
  import { n, t } from '$lib/i18n';

  type Item = Schemas['ChatSummary'];
  type Props = {
    list?: Item[];
    current?: string;
    /** Absent when nobody can write. */
    onnew?: () => void;
    onopen: (id: string) => void;
    ondelete: (item: Item) => void;
    keepDays?: number;
  };
  let { list, current, onnew, onopen, ondelete, keepDays }: Props = $props();

  const states: Record<string, string> = { ended: t('Ended'), full: t('Full'), locked: t('Locked') };
  const locked = t('Uses something that you may no longer see');

  const groups = $derived.by(() => {
    const today = new Date().setHours(0, 0, 0, 0);
    const yesterday = new Date(today).setDate(new Date(today).getDate() - 1);
    const all = list ?? [];
    return [
      { name: t('Today'), items: all.filter((item) => item.last >= today) },
      {
        name: t('Yesterday'),
        items: all.filter((item) => item.last < today && item.last >= yesterday),
      },
      { name: t('Earlier'), items: all.filter((item) => item.last < yesterday) },
    ].filter((group) => group.items.length);
  });
</script>

{#snippet about(item: Item)}
  <span class="block truncate">{item.state === 'locked' ? locked : item.title}</span>
  <span class="block text-xs/5 font-normal text-muted-foreground" title={formatExact(item.last)}>
    {formatAway(item.last)}{states[item.state] ? ` · ${states[item.state]}` : ''}
  </span>
{/snippet}

<div class="flex h-full min-h-0 flex-col">
  {#if onnew}
    <div class="p-3">
      <Button variant="outline" class="w-full justify-start px-3" onclick={onnew}>
        <SquarePen class="size-4 text-brand" aria-hidden="true" />{t('New chat')}
      </Button>
    </div>
  {/if}
  <div class={cn('min-h-0 flex-1 overflow-y-auto px-3 pb-3', !onnew && 'pt-3')}>
    {#each groups as group (group.name)}
      <h3 class="px-3 pt-3 pb-1 text-xs/5 font-semibold text-muted-foreground">{group.name}</h3>
      <ul class="space-y-0.5">
        {#each group.items as item (item.id)}
          <li
            class={cn(
              'group relative rounded-control hover:bg-border/50',
              current === item.id && 'bg-background',
            )}
          >
            {#if item.state === 'locked'}
              <p class="py-2 pr-10 pl-3 text-muted-foreground">{@render about(item)}</p>
            {:else}
              <button
                type="button"
                class={cn(
                  'w-full rounded-control py-2 pr-10 pl-3 text-left',
                  current === item.id && 'font-semibold',
                )}
                aria-current={current === item.id ? 'true' : undefined}
                onclick={() => onopen(item.id)}>{@render about(item)}</button
              >
            {/if}
            <!-- Always there on a touch screen, which cannot point at it first. -->
            <button
              type="button"
              class="absolute top-1/2 right-1 -translate-y-1/2 rounded-control p-2 text-muted-foreground hover:text-danger focus-visible:opacity-100 pointer-fine:opacity-0 pointer-fine:group-hover:opacity-100"
              aria-label={item.state === 'locked'
                ? t('Delete the locked conversation')
                : t('Delete {title}', { title: item.title })}
              onclick={() => ondelete(item)}
            >
              <Trash class="size-4" aria-hidden="true" />
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      {#if list}<p class="px-3 py-3 text-muted-foreground">{t('Your conversations will be here.')}</p>{/if}
    {/each}
  </div>
  <p class="border-t px-6 py-3 text-xs/5 text-muted-foreground">
    {t('Only you can read these.')}
    {#if keepDays}{n(keepDays, 'They are deleted after 1 day.', 'They are deleted after {count} days.')}{/if}
  </p>
</div>

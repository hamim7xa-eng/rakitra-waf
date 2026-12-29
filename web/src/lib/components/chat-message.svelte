<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What someone asked, what the model looked at, and its answer. It is always shown as text. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Check from '@lucide/svelte/icons/check';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import CircleHelp from '@lucide/svelte/icons/circle-help';
  import Copy from '@lucide/svelte/icons/copy';
  import Eye from '@lucide/svelte/icons/eye';
  import Lightbulb from '@lucide/svelte/icons/lightbulb';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import type { Schemas } from '$lib/api/client';
  import { labels, pieces } from '$lib/chat.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import { router } from '$lib/router.svelte';
  import { cn } from '$lib/utils';
  import { n, t } from '$lib/i18n';
  import { localTimes, said } from '$lib/server-text';

  type Props = {
    item: Schemas['ChatMessage'];
    names: Schemas['KnownAs'][];
    /** The start of the ids of facts. */
    id: string;
    /** It is the newest one. */
    last: boolean;
    onevent: (id: string) => void;
    onsent: () => void;
    /** Opens a fact, which can belong to an earlier message. */
    onfact: (number: number) => void;
    onagain?: () => void;
  };
  let { item, names, id, last, onevent, onsent, onfact, onagain }: Props = $props();

  const thinking = $derived(item.state === 'thinking');
  const icons = { guess: CircleHelp, general: BookOpen, advice: Lightbulb };
  /** Chosen by the person. Until then the steps are open while the model works. */
  let chosen = $state<boolean>();
  let unfolded = $state<number[]>([]);
  let copied = $state('');
  const steps = $derived(chosen ?? thinking);

  /** Shows a fact of this message. */
  export async function reveal(number: number) {
    chosen = true;
    if (!unfolded.includes(number)) unfolded = [...unfolded, number];
    await tick();
    const fact = document.getElementById(`${id}-${number}`);
    fact?.scrollIntoView({ block: 'nearest' });
    fact?.focus();
  }

  const fold = (number: number) => {
    unfolded = unfolded.includes(number)
      ? unfolded.filter((other) => other !== number)
      : [...unfolded, number];
  };

  async function copy() {
    const text = item.answer.map((part) => {
      const label = labels[part.kind];
      const warning = part.unknown?.length
        ? `\n(${t('Not in these facts, so check it: {list}', { list: part.unknown.join(', ') })})`
        : '';
      return `${label ? `${label}: ` : ''}${localTimes(part.text)}${warning}`;
    });
    try {
      await navigator.clipboard.writeText(text.join('\n\n'));
      copied = t('Copied');
    } catch {
      copied = t('Select and copy it');
    }
    setTimeout(() => (copied = ''), 2500);
  }
</script>

{#snippet written(text: string)}
  {#each pieces(text, names) as piece, index (index)}{#if piece.event}<button
        type="button"
        class="link font-mono text-[0.95em]"
        onclick={() => onevent(piece.event ?? '')}>{piece.text}</button
      >{:else if piece.incident}<a
        class="link font-mono text-[0.95em]"
        href="/activity/incidents/{piece.incident}"
        onclick={router.follow}>{piece.text}</a
      >{:else}{piece.text}{/if}{/each}
{/snippet}

<li class="scroll-mt-4 space-y-5">
  <div
    class="ml-auto w-fit max-w-[85%] rounded-panel rounded-br-sm border bg-card px-4 py-2.5 text-[15px]/6 wrap-anywhere"
  >
    <p class="sr-only">{t('You asked')}</p>
    <p>{@render written(item.text)}</p>
  </div>

  <div class="flex gap-3 md:gap-4">
    <span
      class="grid size-8 shrink-0 place-items-center rounded-full bg-primary text-primary-foreground"
      aria-hidden="true"
    >
      <Sparkles class={cn('size-4', thinking && 'motion-safe:animate-pulse')} />
    </span>
    <div class="min-w-0 flex-1 space-y-4 pt-1">
      <!-- What it does, one step after the other. Each step has what the company received. -->
      {#if thinking || item.looked.length}
        <div>
          <button
            type="button"
            class="-ml-2 flex min-h-8 max-w-full items-center gap-1.5 rounded-control px-2 text-left text-muted-foreground hover:bg-border/50 hover:text-foreground disabled:pointer-events-none"
            aria-expanded={steps}
            disabled={!item.looked.length}
            onclick={() => (chosen = !steps)}
          >
            <span role={last ? 'status' : undefined} class={cn(thinking && 'shimmer font-semibold')}>
              {#if thinking}
                {t('{provider} is thinking…', { provider: item.provider })}
              {:else}
                {n(item.looked.length, 'Looked at 1 thing', 'Looked at {count} things')}
              {/if}
            </span>
            {#if item.looked.length}
              <ChevronRight
                class={cn('size-4 shrink-0 transition-transform', steps && 'rotate-90')}
                aria-hidden="true"
              />
            {/if}
          </button>
          {#if steps && item.looked.length}
            <ol class="mt-1 ml-2 border-l">
              {#each item.looked as looked, index (index)}
                {const fact = $derived(item.facts[index])}
                {const open = $derived(fact && unfolded.includes(fact.number))}
                <li class="arrive relative pl-5">
                  <span
                    class="absolute top-2 -left-2 grid size-4 place-items-center rounded-full border bg-background"
                    aria-hidden="true"
                  >
                    <Check class="size-2.5 text-success" />
                  </span>
                  {#if fact}
                    <button
                      type="button"
                      class="flex min-h-8 w-full items-center gap-2 rounded-control text-left hover:text-brand"
                      aria-expanded={open}
                      onclick={() => fold(fact.number)}
                    >
                      <span class="min-w-0 wrap-anywhere">{looked}</span>
                      <span class="shrink-0 text-xs/5 text-muted-foreground">{t('fact {number}', { number: fact.number })}</span>
                    </button>
                    {#if open}
                      <ul
                        id="{id}-{fact.number}"
                        tabindex="-1"
                        aria-label={t('Fact {number}', { number: fact.number })}
                        class="mt-1 mb-2 max-h-72 space-y-0.5 overflow-y-auto rounded-control border bg-card p-3 font-mono text-xs/5"
                      >
                        {#each fact.lines as line, number (number)}
                          <li class="wrap-anywhere">{line}</li>
                        {/each}
                      </ul>
                    {/if}
                  {:else}
                    <p class="py-1.5 wrap-anywhere">{looked}</p>
                  {/if}
                </li>
              {/each}
            </ol>
          {/if}
        </div>
      {/if}

      {#if item.state === 'done'}
        <div class="space-y-4 text-[15px]/6">
          {#each item.answer as part, index (index)}
            {const Icon = $derived(icons[part.kind as keyof typeof icons])}
            <div
              class={cn(
                'arrive wrap-anywhere',
                part.kind === 'advice' && 'rounded-card border bg-card p-4',
                part.kind === 'guess' && 'border-l-2 border-warning pl-4',
              )}
            >
              {#if labels[part.kind]}
                <p class="mb-1 flex items-center gap-1.5 text-xs/5 font-semibold text-muted-foreground">
                  {#if Icon}
                    <Icon
                      class={cn('size-3.5', part.kind === 'advice' && 'text-brand')}
                      aria-hidden="true"
                    />
                  {/if}
                  {labels[part.kind]}
                </p>
              {/if}
              <p>
                {@render written(localTimes(part.text))}
                {#each part.facts as number (number)}
                  <button
                    type="button"
                    class="ml-1 inline-grid h-5 min-w-5 place-items-center rounded-full border bg-card px-1 align-text-bottom text-xs/4 text-muted-foreground hover:border-brand hover:text-brand"
                    aria-label={t('fact {number}', { number })}
                    title={t('Show fact {number}', { number })}
                    onclick={() => onfact(number)}>{number}</button
                  >
                {/each}
              </p>
              {#if part.unknown?.length}
                <p class="mt-1 flex items-start gap-1.5 text-sm/5 text-warning">
                  <TriangleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                  {t('Not in these facts, so check it: {list}', { list: part.unknown.join(', ') })}
                </p>
              {/if}
            </div>
          {/each}
        </div>
      {:else if item.state === 'stopped'}
        <p class="text-muted-foreground">{t('Stopped. Nothing more is sent.')}</p>
      {:else if !thinking}
        <div class="rounded-card border border-danger bg-card p-4">
          <p class="font-semibold text-danger">{t('There is no answer')}</p>
          <p class="mt-1 wrap-anywhere">{said(item.error ?? '')}</p>
        </div>
      {/if}

      <div class="-ml-2 flex flex-wrap items-center gap-x-1 text-muted-foreground">
        {#if item.state === 'done'}
          <Button variant="ghost" class="min-h-8 gap-1.5 px-2 text-xs/5 font-normal" onclick={copy}>
            <Copy class="size-3.5" aria-hidden="true" />
            <span role="status">{copied || t('Copy')}</span>
          </Button>
        {/if}
        <Button variant="ghost" class="min-h-8 gap-1.5 px-2 text-xs/5 font-normal" onclick={onsent}>
          <Eye class="size-3.5" aria-hidden="true" />{t('See what was sent')}
        </Button>
        {#if onagain && !thinking && item.state !== 'done'}
          <Button variant="ghost" class="min-h-8 gap-1.5 px-2 text-xs/5 font-normal" onclick={onagain}>
            <RotateCcw class="size-3.5" aria-hidden="true" />{t('Ask again')}
          </Button>
        {/if}
        <span class="px-2 text-xs/5">
          {item.provider}, {item.model}{item.tested ? '' : t(' (not tested)')}
        </span>
      </div>
    </div>
  </div>
</li>

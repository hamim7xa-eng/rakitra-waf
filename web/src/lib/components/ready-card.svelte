<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Whether one rule, or one application, can start to block. -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Clock from '@lucide/svelte/icons/clock';
  import Flag from '@lucide/svelte/icons/flag';
  import type { Schemas } from '$lib/api/client';
  import Advice from '$lib/components/advice.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import { formatNumber } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Item = Schemas['Readiness'];
  type Props = {
    title: string;
    about: string;
    /** The worst state of its rows. */
    state: string;
    rows: { label: string; item: Item }[];
    /** Where the change can be tried. */
    test?: string;
    /** What the AI Advisor is asked about. */
    subject: { rule: string } | { app: string };
    /** Loads an earlier answer right away. */
    eager: boolean;
    action: string;
    onstart?: () => void;
  };
  let { title, about, state: ready, rows, test, subject, eager, action, onstart }: Props = $props();
  const id = $props.id();
  const looks = {
    ready: { icon: CircleCheck, text: t('Safe to start'), color: 'text-success' },
    review: { icon: Flag, text: t('Check the mistakes first'), color: 'text-warning' },
    waiting: { icon: Clock, text: t('Still collecting'), color: 'text-muted-foreground' },
  };
  const look = (name: string) => looks[name as keyof typeof looks] ?? looks.waiting;
  const main = $derived(look(ready));
  const Icon = $derived(main.icon);
  /** `needs more data: 2 of 7 days and 800 of 1000 requests`, see `readiness` in manager.rs. */
  const progress = (why: string) =>
    [...why.matchAll(/(\d+) of (\d+) (\w+)/g)].map(([, now, goal, unit]) => ({
      now: Number(now),
      goal: Number(goal),
      unit,
    }));
  const doubts = (why: string) => Number(why.match(/groups: (\d+)/)?.[1] ?? 0);

  /** Opens what the AI Advisor suggests. The person still decides there. */
  function follow(step: string) {
    if (step === 'start_block') onstart?.();
    else if (step === 'check_mistakes') router.go('/activity/false-positive');
    else if (step === 'try_replay' && test) router.go(test);
  }
</script>

<Card class="p-0">
  <article aria-labelledby={id}>
    <div class="flex flex-wrap items-start gap-x-6 gap-y-2 p-5">
      <div class="min-w-0 flex-1 basis-64">
        <h3 {id} class="text-base/6 font-semibold wrap-anywhere">{title}</h3>
        <p class="text-xs/5 wrap-anywhere text-muted-foreground">{about}</p>
      </div>
      <p class={['flex items-center gap-2 font-semibold', main.color]}>
        <Icon class="size-5" aria-hidden="true" />{main.text}
      </p>
    </div>
    <ul class="border-t">
      {#each rows as { label, item } (label + item.rule)}
        {const parts = $derived(progress(item.why))}
        <li class="flex flex-wrap items-center gap-x-6 gap-y-2 border-t px-5 py-3 first:border-t-0">
          <span class="min-w-0 flex-1 basis-40 font-semibold wrap-anywhere">{label}</span>
          <div class="min-w-0 flex-2 basis-72">
            {#if item.state === 'waiting' && parts.length}
              <div class="flex flex-wrap gap-x-6 gap-y-2">
                {#each parts as { now, goal, unit } (unit)}
                  <div class="min-w-28 flex-1">
                    <p class="text-xs/5">
                      {unit === 'days'
                        ? t('{now} of {goal} days', { now: formatNumber(now), goal: formatNumber(goal) })
                        : t('{now} of {goal} requests', { now: formatNumber(now), goal: formatNumber(goal) })}
                    </p>
                    <div class="h-1.5 overflow-hidden rounded-full bg-border" aria-hidden="true">
                      <div
                        class="h-full rounded-full bg-brand"
                        style:width="{Math.min(100, (now / goal) * 100)}%"
                      ></div>
                    </div>
                  </div>
                {/each}
              </div>
            {:else if item.state === 'review' && doubts(item.why)}
              <span class="text-warning">
                {n(doubts(item.why), 'It may have found real visitors in 1 place.', 'It may have found real visitors in {count} places.')}
              </span>
              {#if session.can('events:read')}
                <a href="/activity/false-positive" class="link" onclick={router.follow}>{t('Check now')}</a>
              {/if}
            {:else if item.state === 'ready'}
              {t('No possible mistakes in {days} days.', { days: item.days })}
            {:else}{said(item.why)}{/if}
          </div>
          <span class="text-muted-foreground sm:w-68 sm:text-right">
            {t('Found {events} in {requests} requests', { events: formatNumber(item.events), requests: formatNumber(item.requests) })}
          </span>
        </li>
      {/each}
    </ul>
    <!-- Without anything found there is nothing to judge. -->
    {#if rows.some(({ item }) => item.events)}
      <div class="px-5 pb-5 empty:hidden"><Advice ready={subject} {eager} onstep={follow} /></div>
    {/if}
    {#if test || onstart}
      <div class="flex flex-wrap items-center justify-end gap-3 border-t bg-background/60 px-5 py-4">
        {#if ready !== 'ready' && onstart}
          <p class="mr-auto text-muted-foreground max-sm:w-full">
            {ready === 'review' ? t('Blocking now could turn away real visitors.') : t('Better wait until there is enough to judge.')}
          </p>
        {/if}
        {#if test}
          <Button variant="outline" onclick={() => router.go(test)}>{t('See who would be blocked')}</Button>
        {/if}
        {#if onstart}
          <Button variant={ready === 'ready' ? 'primary' : 'outline'} onclick={onstart}>{action}</Button>
        {/if}
      </div>
    {/if}
  </article>
</Card>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W16: one question about similar requests. -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import Advice from '$lib/components/advice.svelte';
  import Evidence from '$lib/components/evidence.svelte';
  import ExceptionAdd from '$lib/components/exception-add.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import { looksLike, placeText, settingOf } from '$lib/events';
  import { formatAway, formatExact, formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import type { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = {
    group: Schemas['FalsePositive'];
    titles: RuleTitles;
    busy: boolean;
    onopen: () => void;
    onattack: () => void;
    ondone: (text: string) => void;
  };
  let { group, titles, busy, onopen, onattack, ondone }: Props = $props();
  let allowing = $state(false);
  let days = $state('30');
  let attackButton = $state<HTMLElement>();

  const example = new Resource(() =>
    ask(api.GET('/api/v1/events/{id}', { params: { path: { id: group.example } } })),
  );
  const reason = $derived(
    example.data?.reasons.find(
      (item) => item.rule === group.rule && item.location === group.location,
    ),
  );
  const setting = $derived(settingOf(group.rule, group.app));
  /** The server says it in one of two ways, see `suspicious` in manager.rs. */
  const counted = $derived(/^\d/.test(group.why));
  const id = $props.id();

  /** Opens what the Advisor suggests. Nothing changes until someone decides there. */
  function follow(step: string) {
    if (step === 'let_through') {
      days = '7';
      allowing = true;
    } else if (step === 'mark_attack') attackButton?.querySelector('button')?.focus();
    else if (step === 'open_setting' && setting) router.go(setting.path);
    // The list with IPs is there.
    else onopen();
  }
</script>

<Card class="p-0">
  <article aria-labelledby={id}>
    <div class="flex flex-wrap items-start gap-x-6 gap-y-3 p-5">
      <div class="min-w-0 flex-1 basis-72">
        <h2 {id} class="text-base/6 font-semibold wrap-anywhere">
          {setting
            ? t('{rule}, in {place}', { rule: titles.of(group.rule), place: placeText(group.location) })
            : t('Looked like {rule}, in {place}', { rule: titles.of(group.rule), place: placeText(group.location) })}
        </h2>
        <p class="mt-1 wrap-anywhere text-muted-foreground">
          <span class="font-mono text-xs/4">{group.method} {group.path}</span> · {group.app}
        </p>
      </div>
      <dl class="flex gap-6 sm:text-right">
        <div class="flex flex-col-reverse">
          <dt class="text-xs/4 text-muted-foreground">{n(group.clients, 'visitor', 'visitors')}</dt>
          <dd class="text-lg/6 font-semibold tabular-nums">{formatNumber(group.clients)}</dd>
        </div>
        <div class="flex flex-col-reverse">
          <dt class="text-xs/4 text-muted-foreground">{n(group.events, 'request', 'requests')}</dt>
          <dd class="text-lg/6 font-semibold tabular-nums">{formatNumber(group.events)}</dd>
        </div>
      </dl>
    </div>

    <div class="grid gap-5 border-t p-5 md:grid-cols-2">
      <div class="min-w-0">
        <h3 class="mb-2 font-semibold">{t('What a visitor sent')}</h3>
        {#if reason}
          <Evidence {reason} />
          {#if reason.matched}
            <p class="mt-2 text-xs/4 text-muted-foreground">{t('The marked part looks like {rule}.', { rule: looksLike(titles.of(group.rule)) })}</p>
          {/if}
        {:else if example.error}
          <p class="text-muted-foreground">{example.error}</p>
        {:else if example.data}
          <p class="text-muted-foreground">{t('There is no example anymore.')}</p>
        {:else}
          <div class="h-11 animate-pulse rounded-control bg-border/60">
            <span class="sr-only">{t('Loading')}</span>
          </div>
        {/if}
      </div>
      <div class="min-w-0">
        <h3 class="mb-2 font-semibold">{t('Why it may be a mistake')}</h3>
        <p>
          {#if counted}
            {said(group.why)}. {t('Attackers usually trigger several.')}
          {:else}
            {t('Someone in your team reported it.')}
          {/if}
        </p>
        <p class="mt-2 text-muted-foreground" title={formatExact(group.last)}>
          {t('Last seen {last}.', { last: formatAway(group.last) })}
        </p>
      </div>
    </div>

    <div class="border-t p-5 empty:hidden not-has-[*]:hidden">
      <Advice event={group.example} onstep={follow} />
    </div>

    <div class="flex flex-wrap items-center gap-3 border-t bg-background/60 px-5 py-4">
      <p class="mr-auto font-semibold max-sm:w-full">{t('Is this a real visitor?')}</p>
      <Button variant="ghost" class="font-normal max-sm:order-last max-sm:w-full" onclick={onopen}>{t('See the whole request')}</Button>
      <span class="contents" bind:this={attackButton}>
        <Button
          variant="outline"
          class="max-sm:flex-1"
          disabled={busy || !session.can('events:write')}
          onclick={onattack}>{t('No, an attack')}</Button
        >
      </span>
      {#if setting}
        <Button onclick={() => router.go(setting.path)}>{setting.text}</Button>
      {:else}
        <Button
          class="max-sm:flex-1"
          disabled={!example.data || !session.can('exceptions:write')}
          onclick={() => {
            days = '30';
            allowing = true;
          }}>{t('Yes, let it through')}</Button
        >
      {/if}
    </div>
  </article>
</Card>
{#if allowing && example.data}
  <ExceptionAdd
    event={example.data.event}
    {titles}
    start={days}
    onclose={() => (allowing = false)}
    {ondone}
  />
{/if}

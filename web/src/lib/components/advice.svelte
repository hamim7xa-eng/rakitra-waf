<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The AI Advisor about one event, about a rule that only records, or about what to do first. Shows
     nothing while it is off. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Check from '@lucide/svelte/icons/check';
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleHelp from '@lucide/svelte/icons/circle-help';
  import Clock from '@lucide/svelte/icons/clock';
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import UserCheck from '@lucide/svelte/icons/user-check';
  import { advisor, stepTexts, taskPath, verdicts } from '$lib/advisor.svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AdvisorFacts from '$lib/components/advisor-facts.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatAway, formatExact, formatTime, nextDay } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import { localTimes, said } from '$lib/server-text';

  type Props = {
    /** Without this and `ready`, the question is what to do first. */
    event?: string;
    /** A rule that only records, or an application where no rule blocks. */
    ready?: { rule: string } | { app: string };
    /** Opens what a step is about. The person still decides there. */
    onstep?: (step: string) => void;
    /** Loads an earlier answer right away. Not for lists, where that would be many. */
    eager?: boolean;
  };
  let { event, ready, onstep, eager = false }: Props = $props();
  const id = $props.id();

  let advice = $state.raw<Schemas['Advice']>();
  let preview = $state.raw<Schemas['Facts']>();
  let open = $state(false);
  let busy = $state(false);
  let error = $state('');
  let rated = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;

  const first = $derived(event === undefined && ready === undefined);
  const request = $derived(
    ready
      ? { question: 'ready', ...ready }
      : { question: first ? 'next' : 'event', event: event ?? null },
  );
  const settings = $derived(advisor.state);
  const thinking = $derived(advice?.state === 'thinking');
  const shown = $derived(advice?.facts.length ? advice : preview);
  const about = $derived.by(() => {
    if (!advice?.facts.length) {
      return t('This is what is sent first. Sensitive data is replaced before it leaves this server.');
    }
    return advice.provider
      ? t('This is everything that {provider} received. Sensitive data was replaced first.', { provider: advice.provider })
      : t('This is what Rakitra WAF looked at. Nothing was sent.');
  });
  const used = $derived(settings?.questions_left === 0);

  onMount(() => {
    void start();
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });

  async function start() {
    await advisor.load();
    if (!eager || gone || !advisor.state?.enabled) return;
    try {
      const found = await ask(
        ready
          ? api.GET('/api/v1/advisor/ready', { params: { query: ready } })
          : event === undefined
            ? api.GET('/api/v1/advisor/next')
            : api.GET('/api/v1/advisor/events/{id}', { params: { path: { id: event } } }),
      );
      if (found && !advice) follow(found);
    } catch {
      // There is still the button.
    }
  }

  /** Shows an answer, and asks again while there is none. */
  function follow(next: Schemas['Advice']) {
    if (gone) return;
    advice = next;
    clearTimeout(timer);
    if (next.state === 'thinking') timer = setTimeout(() => look(next.id), 1000);
    else if (next.state !== 'done') void advisor.load();
  }

  const answer = (id: string) => ({ params: { path: { id } } });

  async function look(number: string) {
    try {
      const next = await ask(api.GET('/api/v1/advisor/answers/{id}', answer(number)));
      // It was stopped or asked again in the meantime.
      if (advice?.id === number && thinking) follow(next);
    } catch (problem) {
      if (advice?.id !== number || gone) return;
      advice = undefined;
      error = message(problem);
    }
  }

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const put = (again: boolean) =>
    attempt(async () => {
      open = rated = false;
      const body = { ...request, again };
      try {
        follow(await ask(api.POST('/api/v1/advisor/ask', { body })));
      } finally {
        void advisor.load();
      }
    });

  const stop = () =>
    attempt(async () => {
      if (!advice) return;
      follow(await ask(api.POST('/api/v1/advisor/answers/{id}/stop', answer(advice.id))));
    });

  const rate = (helped: boolean) =>
    attempt(async () => {
      if (!advice) return;
      const { params } = answer(advice.id);
      await ask(api.POST('/api/v1/advisor/answers/{id}/feedback', { params, body: { helped } }));
      advice = { ...advice, helped };
      rated = true;
    });

  const show = () =>
    attempt(async () => {
      if (!open && !advice?.facts.length && !preview) {
        preview = await ask(api.POST('/api/v1/advisor/facts', { body: request }));
      }
      open = !open;
    });

  async function point(number: number) {
    open = true;
    await tick();
    const fact = document.getElementById(`${id}-${number}`);
    fact?.scrollIntoView({ block: 'nearest' });
    fact?.focus();
  }

  const looks = {
    attack: { icon: CircleAlert, color: 'text-danger' },
    visitor: { icon: UserCheck, color: 'text-success' },
    unsure: { icon: CircleHelp, color: 'text-warning' },
    ready: { icon: CircleCheck, color: 'text-success' },
    wait: { icon: Clock, color: 'text-warning' },
  };
</script>

{#snippet askButton(text: string, again: boolean)}
  <Button variant="outline" disabled={busy || used} onclick={() => put(again)}>
    <Sparkles class="size-4 text-brand" aria-hidden="true" />{text}
  </Button>
{/snippet}

{#snippet title()}
  <h2 class="flex items-center gap-2 text-section-title font-semibold">
    <Sparkles class="size-5 shrink-0 text-brand" aria-hidden="true" />{t('What should I do first?')}
  </h2>
{/snippet}

{#snippet pointers(numbers: number[])}
  {#each numbers as number (number)}
    <button
      type="button"
      class="ml-1 rounded-control text-xs/4 whitespace-nowrap text-muted-foreground underline underline-offset-2 hover:text-foreground"
      onclick={() => point(number)}>{t('fact {number}', { number })}</button
    >
  {/each}
{/snippet}

{#snippet todo(step: Schemas['AdviceStep'], task: Schemas['AdviceTask'], number: number)}
  {const path = $derived(taskPath(step.step, task, (scope) => session.can(scope)))}
  <li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
    <span
      class={[
        'grid size-7 shrink-0 place-items-center self-start rounded-full border text-sm/5 font-semibold',
        task.done && 'text-success',
      ]}
    >
      {#if task.done}
        <Check class="size-4" aria-hidden="true" />
      {:else}{number}{/if}
    </span>
    <div class="min-w-0 flex-1 basis-60 wrap-anywhere">
      <p class={['font-semibold', task.done && 'text-muted-foreground']}>
        {said(task.title)}
        {#if task.done}<span class="font-normal text-success">{t('Done')}</span>{/if}
      </p>
      {#if !task.done}
        <p class="text-muted-foreground">
          {localTimes(step.why)}
          {@render pointers(task.facts)}
        </p>
        {#if step.warning}
          <p class="mt-1 flex gap-2">
            <span class="text-warning" aria-hidden="true">⚠</span>{said(step.warning)}
          </p>
        {/if}
      {/if}
    </div>
    {#if !task.done && path !== router.path}
      <Button
        variant="outline"
        class="max-sm:ml-11"
        aria-label={t('Open: {title}', { title: said(task.title) })}
        onclick={() => router.go(path)}>{t('Open')}</Button
      >
    {/if}
  </li>
{/snippet}

{#snippet facts()}
  {#if open && shown}
    <div class="mt-4 border-t pt-4">
      <p class="mb-3 text-muted-foreground">
        {about}
      </p>
      <AdvisorFacts facts={shown.facts} names={shown.names} {id} />
    </div>
  {/if}
{/snippet}

{#if settings?.enabled && (settings.may_ask || advice)}
  <section
    aria-label={first ? t('What should I do first?') : t('AI Advisor')}
    class={['rounded-card border bg-card', first ? 'p-5' : 'p-4']}
  >
    {#if advice?.state === 'done' && advice.answer}
      {const answer = $derived(advice.answer)}
      {const { icon: Icon, color } = $derived(
        looks[answer.verdict as keyof typeof looks] ?? looks.unsure,
      )}
      <div role="status">
        {#if first}
          {@render title()}
        {:else}
          <h4 class="flex items-center gap-2 text-base/6 font-semibold">
            <Icon class={['size-5 shrink-0', color]} aria-hidden="true" />
            {verdicts[answer.verdict] ?? verdicts.unsure}
          </h4>
        {/if}
        <p class="mt-1 wrap-anywhere">{localTimes(answer.summary)}</p>
      </div>
      {#if answer.reasons.length}
        <h5 class="mt-4 font-semibold">{t('Why')}</h5>
        <ul class="mt-1 space-y-1.5">
          {#each answer.reasons as reason, index (index)}
            <li class="flex gap-2">
              <span class="text-muted-foreground" aria-hidden="true">·</span>
              <span class="min-w-0 flex-1 wrap-anywhere">
                {localTimes(reason.text)}
                {@render pointers(reason.facts)}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if answer.steps.length}
        {#if !first}<h5 class="mt-4 font-semibold">{t('What to do')}</h5>{/if}
        <ol class={['divide-y', first ? 'mt-3 border-t' : 'mt-1']}>
          {#each answer.steps as step, index (index)}
            {const known = $derived(stepTexts[step.step])}
            {#if step.task}
              {@render todo(step, step.task, index + 1)}
            {:else if known}
              <li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
                <div class="min-w-0 flex-1 basis-60 wrap-anywhere">
                  <p class="font-semibold">{known.text}</p>
                  <p class="text-muted-foreground">{localTimes(step.why)}</p>
                  {#if step.warning}
                    <p class="mt-1 flex gap-2">
                      <span class="text-warning" aria-hidden="true">⚠</span>{said(step.warning)}
                    </p>
                  {/if}
                </div>
                {#if known.button}
                  <Button variant="outline" onclick={() => onstep?.(step.step)}>{known.button}</Button>
                {/if}
              </li>
            {/if}
          {/each}
        </ol>
      {/if}
      {#if answer.note}<Notice kind="warning" class="mt-3">{said(answer.note)}</Notice>{/if}
      <div class="mt-4 space-y-3 border-t pt-3 text-xs/5">
        <p class="text-muted-foreground">
          {#if advice.provider}
            {t('Written by a language model. It can be wrong.')}
            {advice.provider}, {advice.model}{advice.tested ? '' : t(' (not tested)')},
            {t('asked by {person}', { person: advice.person })}
            <span title={formatExact(advice.time)}>{formatAway(advice.time)}</span>.
          {:else}
            {t('Written by Rakitra WAF. Nothing was sent, because there is nothing to choose from.')}
          {/if}
        </p>
        <div class="flex flex-wrap items-center gap-x-2 gap-y-2 text-sm/5">
          <Button variant="ghost" class="px-2 font-normal" aria-expanded={open} onclick={show}>
            {advice.provider
              ? open ? t('Hide what was sent') : t('See what was sent')
              : open ? t('Hide the facts') : t('See the facts')}
          </Button>
          {#if settings.may_ask}
            <Button
              variant="ghost"
              class="px-2 font-normal"
              disabled={busy || used}
              onclick={() => put(true)}>{t('Ask again')}</Button
            >
          {/if}
          {#if advice.id}
            <span class="ml-auto flex items-center gap-1">
              {#if rated}
                <span role="status" class="text-muted-foreground">{t('Thank you')}</span>
              {:else}
                <span id="{id}-helped" class="text-muted-foreground">{t('Did this help?')}</span>
                {#each [true, false] as helped (helped)}
                  <Button
                    variant="ghost"
                    class={['px-2', advice.helped !== helped && 'font-normal']}
                    aria-describedby="{id}-helped"
                    aria-pressed={advice.helped === helped}
                    disabled={busy}
                    onclick={() => rate(helped)}>{helped ? t('Yes') : t('No')}</Button
                  >
                {/each}
              {/if}
            </span>
          {/if}
        </div>
      </div>
      {@render facts()}
    {:else if thinking && advice}
      <div class="flex flex-wrap items-center gap-3">
        <Sparkles class="size-5 shrink-0 text-brand motion-safe:animate-pulse" aria-hidden="true" />
        <div class="min-w-0 flex-1 basis-48" role="status">
          <p class="font-semibold">{t('{provider} is reading the facts…', { provider: advice.provider })}</p>
          {#if advice.looked.length}
            <p class="wrap-anywhere text-muted-foreground">{t('Looks at: {value}', { value: advice.looked.at(-1) })}</p>
          {/if}
        </div>
        <Button variant="outline" disabled={busy} onclick={stop}>{t('Stop')}</Button>
      </div>
    {:else}
      {#if advice?.state === 'failed'}
        <Notice kind="danger" class="mb-4">
          <p class="font-semibold">{t('There is no answer')}</p>
          <p class="wrap-anywhere">{said(advice.error ?? '')}</p>
        </Notice>
      {:else if advice?.state === 'stopped'}
        <p role="status" class="mb-3">{t('Stopped. Nothing more is sent.')}</p>
      {/if}
      <div class="flex flex-wrap items-center gap-x-4 gap-y-3">
        <div class="min-w-0 flex-1 basis-56">
          {#if first}{@render title()}{:else}<p class="font-semibold">{t('A second opinion')}</p>{/if}
          <p class="text-muted-foreground">
            {#if used}
              {t('All {count} questions of today were asked. You can ask again after {time}.', { count: settings.questions_per_day, time: formatTime(nextDay()) })}
            {:else}
              {first
                ? t('A language model looks at the security check, possible mistakes, and rules that can start to block, and says what matters most.')
                : ready
                  ? t('A language model looks at what was found, and says whether real visitors would be stopped.')
                  : t('A language model looks at the facts and tells you what it thinks.')}
            {/if}
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button
            variant="ghost"
            class="font-normal max-sm:px-0"
            aria-expanded={open}
            disabled={busy}
            onclick={show}
          >
            {open ? t('Hide the facts') : t('See what is sent')}
          </Button>
          {@render askButton(advice ? t('Ask again') : t('Ask the Advisor'), Boolean(advice))}
        </div>
      </div>
      {@render facts()}
    {/if}
    {#if error}<Notice kind="danger" class="mt-3">{error}</Notice>{/if}
  </section>
{/if}

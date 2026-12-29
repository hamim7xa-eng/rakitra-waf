<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W21 -->
<script lang="ts">
  import FileText from '@lucide/svelte/icons/file-text';
  import ListFilter from '@lucide/svelte/icons/list-filter';
  import Shield from '@lucide/svelte/icons/shield';
  import { onDestroy } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import type { Mode } from '$lib/apps';
  import ReplayResult from '$lib/components/replay-result.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, lower } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { modeChange, ruleModes } from '$lib/rules';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';

  const rules = new Resource(() => ask(api.GET('/api/v1/rules')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const drafts = $derived(
    (rules.data ?? []).filter((rule) => rule.mode !== 'block' && !rule.ended),
  );
  const ranges = [
    { value: '1', label: t('1 hour') },
    { value: '24', label: t('24 hours') },
    { value: '168', label: t('7 days') },
    { value: '720', label: t('30 days') },
  ];

  /** Chosen on another page. */
  const wanted = new URLSearchParams(location.hash.slice(1)).get('rule') ?? '';
  let subject = $state<'enforce' | 'rule' | 'yaml'>(wanted ? 'rule' : 'enforce');
  let chosen = $state(wanted);
  let app = $state('');
  let hours = $state('24');
  let yaml = $state('');
  let progress = $state.raw<Schemas['ReplayProgress']>();
  let running = $state.raw<AbortController>();
  let result = $state.raw<Schemas['Replay']>();
  let error = $state('');
  let done = $state('');
  let change = $state.raw<{ title: string; send: Send; plan: Schemas['Plan'] }>();

  const rule = $derived(
    subject === 'rule' ? (drafts.find((item) => item.id === chosen) ?? drafts[0]) : undefined,
  );
  /** Applications in which the rule cannot block. */
  const quiet = $derived(
    (apps.data ?? []).filter(
      (item) =>
        rule &&
        item.mode !== 'block' &&
        (!app || item.name === app) &&
        (rule.apps.length === 0 || rule.apps.includes(item.name)),
    ),
  );
  const percent = $derived(
    progress?.total ? Math.floor((progress.examined * 100) / progress.total) : 0,
  );
  onDestroy(() => running?.abort());

  function reset() {
    result = undefined;
    error = done = '';
  }

  async function run(event: SubmitEvent) {
    event.preventDefault();
    reset();
    const controller = new AbortController();
    const { signal } = controller;
    const id = Array.from(crypto.getRandomValues(new Uint8Array(12)), (byte) =>
      byte.toString(16).padStart(2, '0'),
    ).join('');
    running = controller;
    progress = undefined;
    const timer = setInterval(async () => {
      try {
        const now = await ask(api.GET('/api/v1/replay/{id}', { params: { path: { id } }, signal }));
        if (now.total) progress = now;
      } catch {
        // The replay itself tells what is wrong.
      }
    }, 500);
    try {
      const params = { path: { id: rule?.id ?? '' } };
      const draft = rule && (await ask(api.GET('/api/v1/rules/{id}', { params, signal })));
      const body = {
        app: app || null,
        settings: null,
        rule: draft ? { ...draft.settings, mode: 'block' as const } : null,
        yaml: subject === 'yaml' ? yaml : null,
        since_hours: Number(hours),
        limit: null,
        enforce: subject === 'enforce',
        id,
      };
      result = await ask(api.POST('/api/v1/replay', { body, signal }));
    } catch (problem) {
      if (!signal.aborted) error = message(problem);
    } finally {
      clearInterval(timer);
      if (running === controller) running = undefined;
    }
  }

  function cancel() {
    // The server stops when nobody waits for the answer.
    running?.abort();
    running = undefined;
  }

  async function propose(title: string, prepare: () => Promise<{ send: Send; plan: Schemas['Plan'] }>) {
    error = done = '';
    try {
      change = { title, ...(await prepare()) };
    } catch (problem) {
      error = message(problem);
    }
  }

  const activate = (mode: Mode) => {
    const id = rule?.id ?? '';
    return propose(`${rule?.name}: ${ruleModes[mode]}`, () => modeChange(id, mode));
  };

  const apply = () =>
    propose(t('Use this configuration'), async () => {
      const text = yaml;
      const send: Send = (step) =>
        ask(api.POST('/api/v1/config/apply', { body: { yaml: text, note: '', ...step } }));
      return { send, plan: await send({ dry_run: true, accept_loosening: false }) };
    });

  async function read(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0];
    if (!file) return;
    yaml = await file.text();
    reset();
  }
</script>

{#snippet question(number: number, text: string)}
  <span class="mb-2 flex items-center gap-2 font-semibold">
    <span
      class="grid size-6 place-items-center rounded-full bg-brand/10 text-xs/4 text-brand"
      aria-hidden="true">{number}</span
    >
    {text}
  </span>
{/snippet}

<Title
  text={t('Try a change')}
  about={t('See who would be blocked before it is real. The change is tried on requests that were recorded earlier. Nothing reaches your applications, and no visitor notices.')}
/>
<div class="space-y-4">
  <Card>
    <form onsubmit={run}>
      <fieldset disabled={running !== undefined} class="min-w-0 space-y-6">
        <fieldset class="min-w-0">
          <legend>{@render question(1, t('What do you want to try?'))}</legend>
          <div class="grid gap-3 md:grid-cols-3">
            <Option
              icon={Shield}
              name="subject"
              title={t('Block with everything')}
              text={t('As if all rules that only record would block.')}
              checked={subject === 'enforce'}
              onselect={() => ((subject = 'enforce'), reset())}
            />
            <!-- Both need the configuration of all applications. -->
            {#if session.can('config:read')}
              <Option
                icon={ListFilter}
                name="subject"
                title={t('Block with one rule')}
                text={rules.data && !drafts.length
                  ? t('All rules block already.')
                  : t('As if one rule that is off or only records would block.')}
                checked={subject === 'rule'}
                disabled={rules.data !== undefined && !drafts.length}
                onselect={() => ((subject = 'rule'), reset())}
              />
              <Option
                icon={FileText}
                name="subject"
                title={t('Use another configuration')}
                text={t('For a whole configuration file in YAML.')}
                checked={subject === 'yaml'}
                onselect={() => ((subject = 'yaml'), reset())}
              />
            {/if}
          </div>
          {#if subject === 'rule' && drafts.length}
            <Field label={t('Rule')} class="mt-4 max-w-xl">
              {#snippet control(id)}
                <select
                  {id}
                  class="field"
                  bind:value={() => rule?.id ?? '', (value) => (chosen = value)}
                  onchange={reset}
                >
                  {#each drafts as item (item.id)}
                    <option value={item.id}>{item.name} ({t('now: {mode}', { mode: lower(ruleModes[item.mode]) })})</option>
                  {/each}
                </select>
              {/snippet}
            </Field>
          {/if}
          {#if subject === 'yaml'}
            <div class="mt-4 space-y-4">
              <Field label={t('Read from file')} type="file" accept=".yaml,.yml" onchange={read} />
              <Field label="YAML" hint={t('The whole configuration, not just the part that changes.')}>
                {#snippet control(id)}
                  <textarea
                    {id}
                    class="field h-64 py-2 font-mono text-xs/4"
                    spellcheck="false"
                    required
                    bind:value={yaml}
                    oninput={reset}
                  ></textarea>
                {/snippet}
              </Field>
            </div>
          {/if}
        </fieldset>
        <div>
          {@render question(2, t('On which requests?'))}
          <div class="flex flex-wrap items-center gap-3">
            <Choice label={t('From the last')} options={ranges} bind:value={hours} onchange={reset} />
            <select class="field w-auto" aria-label={t('Application')} bind:value={app} onchange={reset}>
              <option value="">{t('All applications')}</option>
              {#each apps.data ?? [] as item (item.name)}<option>{item.name}</option>{/each}
            </select>
          </div>
        </div>
        {#if quiet.length}
          <Notice kind="warning">
            {quiet.length === 1
              ? t('{names} only records, so this rule cannot block there.', { names: quiet[0]?.name })
              : t('{names} only record, so this rule cannot block there.', { names: quiet.map((item) => item.name).join(', ') })}
          </Notice>
        {/if}
        {#if rules.error || apps.error}<Notice kind="danger">{rules.error || apps.error}</Notice>{/if}
        {#if !running}
          <div class="flex justify-end"><Button type="submit">{t('Show the effect')}</Button></div>
        {/if}
      </fieldset>
    </form>
    {#if running}
      <div class="mt-4 flex flex-wrap items-center gap-4">
        <progress
          class="progress min-w-40 flex-1"
          aria-label={t('Progress')}
          max="100"
          value={progress ? percent : undefined}
        ></progress>
        <span>
          {#if progress}
            {t('{percent}%, {examined} of {total} requests', { percent, examined: formatNumber(progress.examined), total: formatNumber(progress.total) })}
          {:else}{t('Preparing…')}{/if}
        </span>
        <Button variant="outline" onclick={cancel}>{t('Cancel')}</Button>
      </div>
    {/if}
  </Card>
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  {#if error}
    <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
  {/if}
  {#if result}
    <ReplayResult {result} />
    {#if subject === 'enforce'}
      <p>
        {t('Nothing changed yet.')}
        <a href="/protection/readiness" class="link" onclick={router.follow}>
          {t('See which rules are ready to block')}
        </a>
      </p>
    {:else if session.can('config:write')}
      <div class="flex flex-wrap items-center justify-end gap-3">
        <p class="mr-auto text-muted-foreground">{t('Nothing changed yet.')}</p>
        {#if rule}
          {#if rule.mode === 'off'}
            <Button variant="outline" onclick={() => activate('detect')}>{t('Only record')}</Button>
          {/if}
          <Button onclick={() => activate('block')}>{t('Start to block')}</Button>
        {:else}
          <Button onclick={apply}>{t('Review and use it')}</Button>
        {/if}
      </div>
    {/if}
  {/if}
</div>
{#if change}
  <Review
    title={change.title}
    plan={change.plan}
    send={change.send}
    onclose={() => (change = undefined)}
    ondone={async (text) => {
      reset();
      done = text;
      subject = 'enforce';
      chosen = '';
      await Promise.all([rules.refresh(), apps.refresh()]);
    }}
  />
{/if}

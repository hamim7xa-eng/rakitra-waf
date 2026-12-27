<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W21 -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { modeNames, type Mode } from '$lib/apps';
  import ReplayResult from '$lib/components/replay-result.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { modeChange } from '$lib/rules';
  import { session } from '$lib/session.svelte';

  const rules = new Resource(() => ask(api.GET('/api/v1/rules')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const drafts = $derived(
    (rules.data ?? []).filter((rule) => rule.mode !== 'block' && !rule.ended),
  );
  const ranges = [
    [1, 'Last hour'],
    [24, 'Last 24 hours'],
    [7 * 24, 'Last 7 days'],
    [30 * 24, 'Last 30 days'],
  ] as const;

  /** `rule:` and its id, or one of the others. */
  let subject = $state('enforce');
  let app = $state('');
  let hours = $state(24);
  let yaml = $state('');
  let progress = $state.raw<Schemas['ReplayProgress']>();
  let running = $state.raw<AbortController>();
  let result = $state.raw<Schemas['Replay']>();
  let error = $state('');
  let done = $state('');
  let change = $state.raw<{ title: string; send: Send; plan: Schemas['Plan'] }>();

  const rule = $derived(drafts.find((item) => `rule:${item.id}` === subject));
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
        since_hours: hours,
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
    return propose(`${id}: ${modeNames[mode]}`, () => modeChange(id, mode));
  };

  const apply = () =>
    propose('Apply configuration', async () => {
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

<Title
  text="Replay"
  about="Try a change against requests that were already recorded. Nothing is sent to your applications."
/>
<div class="space-y-4">
  <Card>
    <form onsubmit={run}>
      <fieldset disabled={running !== undefined} class="min-w-0 space-y-4">
        <div class="grid items-start gap-4 md:grid-cols-3">
          <Field
            label="Change to test"
            hint={subject === 'yaml' ? undefined : 'Calculated as if it were already blocking.'}
          >
            {#snippet control(id)}
              <select {id} class="field" bind:value={subject} onchange={reset}>
                <option value="enforce">Everything that only records</option>
                {#if drafts.length}
                  <optgroup label="A single rule">
                    {#each drafts as item (item.id)}
                      <option value="rule:{item.id}">
                        {item.name} ({item.id}, {modeNames[item.mode]})
                      </option>
                    {/each}
                  </optgroup>
                {/if}
                <option value="yaml">YAML configuration</option>
              </select>
            {/snippet}
          </Field>
          <Field label="Against">
            {#snippet control(id)}
              <select {id} class="field" bind:value={hours} onchange={reset}>
                {#each ranges as [value, label] (value)}<option {value}>{label}</option>{/each}
              </select>
            {/snippet}
          </Field>
          <Field label="Application">
            {#snippet control(id)}
              <select {id} class="field" bind:value={app} onchange={reset}>
                <option value="">All</option>
                {#each apps.data ?? [] as item (item.name)}<option>{item.name}</option>{/each}
              </select>
            {/snippet}
          </Field>
        </div>
        {#if subject === 'yaml'}
          <Field label="Read from file" type="file" accept=".yaml,.yml" onchange={read} />
          <Field label="YAML" hint="The whole configuration, not just the part that changes.">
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
        {/if}
        {#if quiet.length}
          <Notice kind="warning">
            {quiet.map((item) => item.name).join(', ')}: not in Protect mode, so this rule can only
            flag there.
          </Notice>
        {/if}
        {#if rules.error || apps.error}<Notice kind="danger">{rules.error || apps.error}</Notice>{/if}
        {#if !running}
          <div class="flex justify-end"><Button type="submit">Run</Button></div>
        {/if}
      </fieldset>
    </form>
    {#if running}
      <div class="mt-4 flex flex-wrap items-center gap-4">
        <progress
          class="progress min-w-40 flex-1"
          aria-label="Replay progress"
          max="100"
          value={progress ? percent : undefined}
        ></progress>
        <span>
          {#if progress}
            {percent}%, {formatNumber(progress.examined)} of {formatNumber(progress.total)} requests
          {:else}Preparing…{/if}
        </span>
        <Button variant="outline" onclick={cancel}>Cancel</Button>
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
        To enable them one at a time, see
        <a href="/protection/readiness" class="link" onclick={router.follow}>Blocking readiness</a>.
      </p>
    {:else if session.can('config:write')}
      <div class="flex flex-wrap justify-end gap-2">
        {#if rule}
          {#if rule.mode === 'off'}
            <Button variant="outline" onclick={() => activate('detect')}>
              Enable in Detect mode
            </Button>
          {/if}
          <Button onclick={() => activate('block')}>Enable and block</Button>
        {:else}
          <Button onclick={apply}>Review changes</Button>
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
      await Promise.all([rules.refresh(), apps.refresh()]);
    }}
  />
{/if}

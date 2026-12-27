<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W19 -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, ask, message, Refused, type Schemas } from '$lib/api/client';
  import { modeNames, type Mode } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import RuleConditions from '$lib/components/rule-conditions.svelte';
  import RuleTest from '$lib/components/rule-test.svelte';
  import RuleYaml from '$lib/components/rule-yaml.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { router } from '$lib/router.svelte';
  import { actionNames, detectorNames, newRule, toRows, type RuleSettings } from '$lib/rules';
  import { session } from '$lib/session.svelte';
  import { cn } from '$lib/utils';

  type Rule = Schemas['RuleConfig'];
  type Props = { id?: string; patch?: boolean };
  let { id, patch = false }: Props = $props();
  const mayWrite = $derived(session.can('config:write'));
  const list = '/protection';

  let settings = $state<RuleSettings>();
  let saved = $state('');
  let revision = $state<string | null>(null);
  let apps = $state.raw<string[]>([]);
  let view = $state<'visual' | 'yaml'>('visual');
  let text = $state('');
  let problem = $state.raw<Schemas['RuleText']>();
  let round = $state(0);
  let results = $state.raw<Schemas['Comparison'][]>([]);
  let note = $state('');
  let plan = $state.raw<Schemas['Plan']>();
  let removal = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');
  let busy = $state(false);

  const custom = $derived(settings?.detector == null);
  const simple = $derived(settings !== undefined && toRows(settings.when) !== undefined);
  const changed = $derived(!id || (settings !== undefined && JSON.stringify(settings) !== saved));

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = '';
    try {
      await work();
    } catch (caught) {
      error = message(caught);
    } finally {
      busy = false;
    }
  }

  const load = () =>
    attempt(async () => {
      const [known, rules] = await Promise.all([
        ask(api.GET('/api/v1/apps')),
        id ? undefined : ask(api.GET('/api/v1/rules')),
      ]);
      apps = known.map((app) => app.name);
      if (id) {
        const detail = await ask(api.GET('/api/v1/rules/{id}', { params: { path: { id } } }));
        settings = detail.settings as RuleSettings;
        revision = detail.revision;
        text = detail.yaml;
      } else {
        settings = newRule(patch, rules?.map((rule) => rule.id) ?? []);
      }
      problem = undefined;
      saved = JSON.stringify(settings);
      round += 1;
      if (toRows(settings.when) === undefined) view = 'yaml';
      if (view === 'yaml') await write();
    });
  untrack(() => void load());

  /** The visual settings as text. */
  async function write() {
    const body = { settings: $state.snapshot(settings) as Rule, yaml: null };
    text = (await ask(api.POST('/api/v1/rule-text', { body }))).yaml;
    problem = undefined;
  }

  /** The text as settings. The problem is shown at its line. */
  async function read(yaml: string) {
    const answer = await ask(api.POST('/api/v1/rule-text', { body: { settings: null, yaml } }));
    // Someone may have typed on.
    if (yaml !== text) return;
    problem = answer;
    if (answer.settings) settings = answer.settings as RuleSettings;
  }

  /** What is on the screen, whichever way it is written. */
  async function current(): Promise<Rule> {
    if (view === 'yaml') {
      await read(text);
      if (problem?.error) throw new Refused('Fix the YAML first.', 0);
    }
    return $state.snapshot(settings) as Rule;
  }

  const show = (next: typeof view) =>
    attempt(async () => {
      if (next === view) return;
      if (next === 'yaml') await write();
      else {
        await current();
        if (!simple) throw new Refused('These conditions are too deeply nested for the visual editor.', 0);
        round += 1;
      }
      results = [];
      view = next;
    });

  const send: Send = (step) => {
    const body = { settings: $state.snapshot(settings) as Rule, revision, note, ...step };
    if (!id) return ask(api.POST('/api/v1/rules', { body }));
    return ask(api.POST('/api/v1/rules/{id}', { params: { path: { id } }, body }));
  };
  const sendRemoval: Send = (step) =>
    ask(api.POST('/api/v1/rules/{id}/remove', { params: { path: { id: id ?? '' } }, body: step }));

  /** A rule that only records is tried as if it would block. That is what people want to know. */
  const impact = () => {
    const rule = $state.snapshot(settings) as Rule;
    if (rule.mode === 'detect') rule.mode = 'block';
    const body = { app: null, settings: null, rule, yaml: null, since_hours: 24, limit: null };
    return ask(api.POST('/api/v1/replay', { body: { ...body, enforce: false, id: null } }));
  };

  const preview = (mode?: Mode) =>
    attempt(async () => {
      done = '';
      await current();
      if (settings && mode) settings.mode = mode;
      if (view === 'yaml') await write();
      plan = await send({ dry_run: true, accept_loosening: false });
    });

  async function finish(answer: string) {
    if (!id) return router.go(`${list}/rules/${settings?.id}`);
    done = answer;
    note = '';
    await load();
  }

  const toggle = (app: string, chosen: boolean) => {
    if (!settings) return;
    const others = settings.apps.filter((name) => name !== app);
    settings.apps = chosen ? [...others, app] : others;
  };
</script>

<a href={list} class="link" onclick={router.follow}>All rules</a>
<Title
  text={id ?? (patch ? 'New virtual patch' : 'New rule')}
  about={id ? settings?.name : 'Starts in Detect mode: it records matches but does not block yet.'}
>
  {#if id && mayWrite && settings}
    <Button
      variant="outline"
      disabled={busy}
      onclick={() =>
        attempt(async () => {
          removal = await sendRemoval({ dry_run: true, accept_loosening: false });
        })}>Delete</Button
    >
  {/if}
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}
  <Notice kind="danger" class="mb-4"><p class="whitespace-pre-wrap">{error}</p></Notice>
{/if}

{#if settings}
  <form
    class="space-y-4"
    onsubmit={(event) => {
      event.preventDefault();
      void preview();
    }}
  >
    <div role="group" aria-label="How to write" class="flex gap-2">
      {#each [['visual', 'Visual'], ['yaml', 'YAML']] as const as [value, label] (value)}
        <Button
          variant={view === value ? 'primary' : 'outline'}
          aria-pressed={view === value}
          disabled={busy}
          onclick={() => show(value)}>{label}</Button
        >
      {/each}
    </div>
    <fieldset disabled={!mayWrite} class="min-w-0">
      <Card class="space-y-4">
        {#if view === 'yaml'}
          <RuleYaml bind:text {problem} oncheck={(yaml) => attempt(() => read(yaml))} />
        {:else}
          {#key round}
            <div class="grid gap-4 sm:grid-cols-2">
              <Field label="Name" required bind:value={settings.name} />
              <Field
                label="ID"
                hint={id ? 'Cannot be changed, because events refer to it.' : 'Lowercase letters, numbers, and -.'}
                pattern="[a-z0-9\-]+"
                required
                disabled={Boolean(id)}
                bind:value={settings.id}
              />
            </div>
            {#if settings.detector}
              <p>
                Built-in rule: <strong>{detectorNames[settings.detector]}</strong>. How it detects is
                fixed; you can change its score, mode, and applications.
              </p>
            {:else}
              <RuleConditions bind:when={settings.when} bind:results />
            {/if}
            {#if settings.detector === 'upload'}
              <Check
                label="Restrict file types"
                checked={settings.upload !== null}
                onchange={(on) => {
                  if (!settings) return;
                  settings.upload = on
                    ? { max_bytes: null, allow_extensions: [], deny_extensions: [] }
                    : null;
                }}
              />
              {#if settings.upload}
                <div class="grid gap-4 sm:grid-cols-3">
                  <Field
                    label="Largest size (bytes)"
                    type="number"
                    min="1"
                    bind:value={settings.upload.max_bytes}
                  />
                  <Lines
                    label="Only these extensions"
                    placeholder="jpg"
                    bind:value={settings.upload.allow_extensions}
                  />
                  <Lines
                    label="Refuse these extensions"
                    placeholder="svg"
                    bind:value={settings.upload.deny_extensions}
                  />
                </div>
              {/if}
            {/if}
            <div class="grid gap-4 sm:grid-cols-3">
              <Field label="On match">
                {#snippet control(control)}
                  {#if settings}
                    <select id={control} class="field" bind:value={settings.action}>
                      {#each Object.entries(actionNames) as [value, label] (value)}
                        {#if value !== 'allow' || custom}<option {value}>{label}</option>{/if}
                      {/each}
                    </select>
                  {/if}
                {/snippet}
              </Field>
              {#if settings.action === 'score'}
                <Field label="Score" type="number" min="1" required bind:value={settings.score} />
              {/if}
              {#if id}
                <Field label="Mode">
                  {#snippet control(control)}
                    {#if settings}
                      <select id={control} class="field" bind:value={settings.mode}>
                        {#each Object.entries(modeNames) as [value, label] (value)}
                          <option {value}>{label}</option>
                        {/each}
                      </select>
                    {/if}
                  {/snippet}
                </Field>
              {/if}
            </div>
            {#if settings.action === 'allow'}
              <Notice kind="warning">
                Matching requests are not checked by any rule after this one. Keep the conditions as
                narrow as possible.
              </Notice>
            {/if}
            <fieldset class="space-y-2">
              <legend class="font-semibold">Applications</legend>
              <div class="flex flex-wrap gap-x-6 gap-y-2">
                {#each apps as app (app)}
                  <Check
                    label={app}
                    checked={settings.apps.includes(app)}
                    onchange={(chosen) => toggle(app, chosen)}
                  />
                {/each}
              </div>
              {#if settings.apps.length === 0}
                <p class="text-muted-foreground">Nothing selected, so it applies to all.</p>
              {/if}
            </fieldset>
            <div class="grid gap-4 sm:grid-cols-2">
              <Field
                label="Reason, or CVE or ticket number"
                required={patch}
                bind:value={
                  () => settings?.note ?? '',
                  (value) => settings && (settings.note = value || null)
                }
              />
              <Field
                label="Last day in effect"
                hint="Optional. After that day (UTC) the rule has no effect."
                type="date"
                bind:value={
                  () => settings?.expires ?? '',
                  (value) => settings && (settings.expires = value || null)
                }
              />
            </div>
          {/key}
        {/if}
      </Card>
    </fieldset>
    {#if settings.detector !== 'data_leak' && settings.detector !== 'error_leak'}
      <RuleTest settings={current} ontest={(found) => (results = found)} />
    {/if}
    {#if !mayWrite}
      <p class="text-muted-foreground">Changing rules requires the Admin role.</p>
    {:else if changed || view === 'yaml'}
      <Card class={cn('space-y-3 p-4', id && 'sticky bottom-0')}>
        <div class="flex flex-wrap items-end gap-3">
          <Field label="Change note" class="min-w-40 flex-1" bind:value={note} />
          {#if id}
            <Button variant="outline" disabled={busy} onclick={load}>Discard</Button>
            <Button type="submit" disabled={busy}>Review changes</Button>
          {:else}
            <Button
              variant="outline"
              disabled={busy}
              onclick={(event) => {
                if (event.currentTarget.form?.reportValidity()) void preview('off');
              }}>Save as disabled</Button
            >
            <Button
              disabled={busy}
              onclick={(event) => {
                if (event.currentTarget.form?.reportValidity()) void preview('detect');
              }}>Enable in Detect mode</Button
            >
          {/if}
        </div>
      </Card>
    {/if}
  </form>
{:else if !error}
  <p role="status" class="text-muted-foreground">Loading…</p>
{/if}

{#if plan}
  <Review
    title={id ? `Edit rule ${id}` : 'Add rule'}
    {plan}
    {send}
    impact={session.can('replay') && settings?.mode !== 'off' ? impact : undefined}
    impactNote={settings?.mode === 'detect' ? 'Calculated as if this rule were already blocking.' : ''}
    onclose={() => (plan = undefined)}
    ondone={finish}
  />
{/if}
{#if removal}
  <Review
    title="Delete rule {id}"
    plan={removal}
    send={sendRemoval}
    onclose={() => (removal = undefined)}
    ondone={() => router.go(list)}
  />
{/if}

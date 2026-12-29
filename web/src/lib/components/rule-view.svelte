<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W19 -->
<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import Ban from '@lucide/svelte/icons/ban';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Eye from '@lucide/svelte/icons/eye';
  import Gauge from '@lucide/svelte/icons/gauge';
  import ListFilter from '@lucide/svelte/icons/list-filter';
  import Octagon from '@lucide/svelte/icons/octagon';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Shield from '@lucide/svelte/icons/shield';
  import Upload from '@lucide/svelte/icons/upload';
  import { untrack } from 'svelte';
  import { api, ask, message, Refused, type Schemas } from '$lib/api/client';
  import type { Mode } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import RuleConditions from '$lib/components/rule-conditions.svelte';
  import RuleTest from '$lib/components/rule-test.svelte';
  import RuleYaml from '$lib/components/rule-yaml.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { router } from '$lib/router.svelte';
  import {
    conditionText,
    detectorAbout,
    newRule,
    ruleExamples,
    ruleModes,
    toRows,
    type RuleSettings,
  } from '$lib/rules';
  import { session } from '$lib/session.svelte';
  import { cn } from '$lib/utils';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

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
      if (problem?.error) throw new Refused(t('Fix the YAML first.'), 0);
    }
    return $state.snapshot(settings) as Rule;
  }

  const show = (next: typeof view) =>
    attempt(async () => {
      if (next === view) return;
      if (next === 'yaml') await write();
      else {
        await current();
        if (!simple) throw new Refused(t('These conditions are too deeply nested for the visual editor.'), 0);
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

  const sentence = $derived(settings?.detector ? undefined : conditionText(settings?.when ?? null));
  const actions = [
    {
      value: 'score',
      icon: Gauge,
      title: t('Add to the score'),
      text: t('Blocks once the score of all rules together is high enough. Best for signs that are not certain.'),
    },
    {
      value: 'block',
      icon: Ban,
      title: t('Block right away'),
      text: t('One match is enough. Best when a real visitor never sends this.'),
    },
    {
      value: 'allow',
      icon: CircleCheck,
      title: t('Let it through'),
      text: t('Skips every rule that comes after this one. Attacks in such a request get through too.'),
    },
  ] as const;
  const modes = [
    { value: 'block', icon: Shield, text: t('Acts on what it finds, in applications that block.') },
    { value: 'detect', icon: Eye, text: t('Writes down what it finds. The request gets through.') },
    { value: 'off', icon: Octagon, text: t('Does nothing, but keeps its settings.') },
  ] as const;

  function use(example: (typeof ruleExamples)[number]) {
    if (!settings) return;
    settings.name = example.name;
    settings.when = structuredClone(example.when);
    settings.action = 'block';
    results = [];
    round += 1;
  }

  const toggle = (app: string, chosen: boolean) => {
    if (!settings) return;
    const others = settings.apps.filter((name) => name !== app);
    settings.apps = chosen ? [...others, app] : others;
  };
</script>

<a
  href={list}
  class="mb-3 inline-flex items-center gap-1.5 text-muted-foreground hover:text-brand"
  onclick={router.follow}><ArrowLeft class="size-4" aria-hidden="true" /> {t('All rules')}</a
>
<Title
  text={id ? (settings?.name ?? id) : patch ? t('Close a known hole') : t('Add a rule')}
  about={id
    ? settings?.detector
      ? detectorAbout[settings.detector]
      : (settings?.note ?? undefined)
    : patch
      ? t('Block requests that use a hole in your application, until the application itself is fixed. This is called a virtual patch.')
      : t('Say which requests you do not want. A new rule only records at first, so nobody is blocked by mistake.')}
>
  {#if id && mayWrite && settings}
    <Button
      variant="outline"
      disabled={busy}
      onclick={() =>
        attempt(async () => {
          removal = await sendRemoval({ dry_run: true, accept_loosening: false });
        })}>{t('Delete')}</Button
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
    {#if !id && view === 'visual'}
      <div>
        <p id="examples" class="mb-2 font-semibold">{t('Start from an example')}</p>
        <div role="group" aria-labelledby="examples" class="flex flex-wrap gap-2">
          {#each ruleExamples as example (example.title)}
            <button
              type="button"
              class="min-h-10 rounded-full border bg-card px-4 hover:border-brand hover:text-brand"
              onclick={() => use(example)}>{example.title}</button
            >
          {/each}
        </div>
      </div>
    {/if}
    <fieldset disabled={!mayWrite} class="min-w-0 space-y-4">
      {#if view === 'yaml'}
        <Card>
          <RuleYaml bind:text {problem} oncheck={(yaml) => attempt(() => read(yaml))} />
        </Card>
      {:else}
        {#key round}
          {#if settings.detector}
            {#if id}
              {@render behaviour(settings)}
            {/if}
          {:else}
            <Section
              icon={ListFilter}
              title={t('Which requests?')}
              about={t('The rule matches when the request fits this.')}
            >
              <RuleConditions bind:when={settings.when} bind:results />
              {#if sentence}
                <p class="rounded-control bg-background p-3 wrap-anywhere" role="status">
                  <Say text={t('<b>In words:</b> when {sentence}.')} values={{ sentence }} />
                </p>
              {/if}
            </Section>
            {#if id}{@render behaviour(settings)}{/if}
          {/if}
          <Section
            icon={Ban}
            title={t('What should happen on a match?')}
            about={t('Only while the rule blocks. An application sets from which score it blocks.')}
          >
            <div class="grid gap-3 md:grid-cols-3">
              {#each actions as option (option.value)}
                {#if option.value !== 'allow' || custom}
                  <Option
                    icon={option.icon}
                    name="action"
                    title={option.title}
                    text={option.text}
                    checked={settings.action === option.value}
                    onselect={() => settings && (settings.action = option.value)}
                  />
                {/if}
              {/each}
            </div>
            {#if settings.action === 'score'}
              <Field
                label={t('Points')}
                hint={t('Applications block from 5 points, unless you changed that.')}
                type="number"
                min="1"
                class="max-w-xs"
                required
                bind:value={settings.score}
              />
            {:else if settings.action === 'allow'}
              <Notice kind="warning">
                {t('This weakens the protection. Match as few requests as possible. For one value that is blocked by mistake, an exception is safer.')}
              </Notice>
            {/if}
          </Section>
          {#if settings.detector === 'upload'}
            <Section
              icon={Upload}
              title={t('Which files may be uploaded?')}
              about={t('Files that could run on a server are always refused. You can be stricter.')}
            >
              <Switch
                label={t('Set limits for all uploads')}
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
                    label={t('Largest size (bytes)')}
                    hint={t('5242880 is 5 MB. Empty for no limit.')}
                    type="number"
                    min="1"
                    bind:value={settings.upload.max_bytes}
                  />
                  <Lines
                    label={t('Only these file types')}
                    hint={t('One per line, such as jpg. Empty for all.')}
                    placeholder="jpg"
                    bind:value={settings.upload.allow_extensions}
                  />
                  <Lines
                    label={t('Never these file types')}
                    hint={t('One per line, such as svg.')}
                    placeholder="svg"
                    bind:value={settings.upload.deny_extensions}
                  />
                </div>
              {/if}
            </Section>
          {/if}
          <Section
            icon={Pencil}
            title={t('Name and place')}
            about={t('So that others understand later what this rule is for.')}
          >
            <div class="grid gap-4 sm:grid-cols-2">
              <Field label={t('Name')} required bind:value={settings.name} />
              <Field
                label={t('ID')}
                hint={id ? t('Stays the same, because events refer to it.') : t('Shown in events. Lowercase letters, numbers, and -.')}
                pattern="[a-z0-9\-]+"
                required
                disabled={Boolean(id)}
                bind:value={settings.id}
              />
              <Field
                label={patch ? t('CVE, ticket, or reason') : t('Reason')}
                hint={patch ? undefined : t('Optional. A CVE or ticket number is useful too.')}
                required={patch}
                bind:value={
                  () => settings?.note ?? '',
                  (value) => settings && (settings.note = value || null)
                }
              />
              <Field
                label={t('Last day')}
                hint={t('Optional. After this day (UTC) the rule does nothing.')}
                type="date"
                bind:value={
                  () => settings?.expires ?? '',
                  (value) => settings && (settings.expires = value || null)
                }
              />
            </div>
            <fieldset class="space-y-2">
              <legend class="mb-1 font-semibold">{t('Applications')}</legend>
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
                <p class="text-muted-foreground">{t('None selected, so it works for all of them.')}</p>
              {/if}
            </fieldset>
          </Section>
        {/key}
      {/if}
    </fieldset>
    {#if settings.detector !== 'data_leak' && settings.detector !== 'error_leak'}
      <RuleTest settings={current} ontest={(found) => (results = found)} />
    {/if}
    <div class="flex flex-wrap items-center gap-3">
      <span class="text-muted-foreground">{t('Edit as')}</span>
      <Choice
        label={t('Edit as')}
        options={[
          { value: 'visual', label: t('Form') },
          { value: 'yaml', label: 'YAML' },
        ]}
        bind:value={() => view, (value) => void show(value as typeof view)}
      />
    </div>
    {#if !mayWrite}
      <p class="text-muted-foreground">{t('Only an Admin can change rules.')}</p>
    {:else if changed || view === 'yaml'}
      <Card class={cn('space-y-3 p-4', id && 'sticky bottom-0 shadow-lg')}>
        <div class="flex flex-wrap items-end gap-3">
          <Field label={t('Note for the history (optional)')} class="min-w-40 flex-1" bind:value={note} />
          {#if id}
            <Button variant="outline" disabled={busy} onclick={load}>{t('Discard')}</Button>
            <Button type="submit" disabled={busy}>{t('Review changes')}</Button>
          {:else}
            <Button
              variant="outline"
              disabled={busy}
              onclick={(event) => {
                if (event.currentTarget.form?.reportValidity()) void preview('off');
              }}>{t('Save, but keep it off')}</Button
            >
            <Button
              disabled={busy}
              onclick={(event) => {
                if (event.currentTarget.form?.reportValidity()) void preview('detect');
              }}>{t('Start recording')}</Button
            >
          {/if}
        </div>
      </Card>
    {/if}
  </form>
{:else if !error}
  <p role="status" class="text-muted-foreground">{t('Loading…')}</p>
{/if}

{#if plan}
  <Review
    title={id ? t('Change “{name}”', { name: settings?.name }) : t('Add this rule')}
    {plan}
    {send}
    impact={session.can('replay') && settings?.mode !== 'off' ? impact : undefined}
    impactNote={settings?.mode === 'detect' ? t('This is as if the rule already blocked.') : ''}
    onclose={() => (plan = undefined)}
    ondone={finish}
  />
{/if}
{#if removal}
  <Review
    title={t('Delete “{name}”', { name: settings?.name })}
    plan={removal}
    send={sendRemoval}
    onclose={() => (removal = undefined)}
    ondone={() => router.go(list)}
  />
{/if}

{#snippet behaviour(rule: RuleSettings)}
  <Section
    icon={Shield}
    title={t('What does this rule do now?')}
    about={t('Let a rule record for some days before it blocks, to see whether it finds real visitors.')}
  >
    <div class="grid gap-3 md:grid-cols-3">
      {#each modes as option (option.value)}
        <Option
          icon={option.icon}
          name="mode"
          title={ruleModes[option.value]}
          text={option.text}
          checked={rule.mode === option.value}
          onselect={() => (rule.mode = option.value)}
        />
      {/each}
    </div>
  </Section>
{/snippet}

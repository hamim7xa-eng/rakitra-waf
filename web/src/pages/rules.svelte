<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W18 -->
<script lang="ts">
  import Flag from '@lucide/svelte/icons/flag';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import type { Mode } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import RuleIcon from '$lib/components/rule-icon.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { actionText, detectorAbout, modeChange, ruleModes } from '$lib/rules';
  import { session } from '$lib/session.svelte';

  type Rule = Schemas['RuleSummary'];
  const rules = new Resource(() => ask(api.GET('/api/v1/rules')));
  /** Groups of requests that a rule may have blocked by mistake. */
  const mistakes = session.can('events:read')
    ? new Resource(() => ask(api.GET('/api/v1/false-positives')))
    : undefined;
  let search = $state('');
  let mode = $state('');
  const mayWrite = $derived(session.can('config:write'));
  const all = $derived(rules.data ?? []);
  const inMode = (value: string) =>
    all.filter((rule) => !value || (!rule.ended && rule.mode === value));
  const shown = $derived(
    inMode(mode).filter((rule) =>
      `${rule.id} ${rule.name} ${rule.note ?? ''} ${rule.detector ? detectorAbout[rule.detector] : ''}`
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
    ),
  );
  const custom = $derived(shown.filter((rule) => !rule.detector));
  const builtin = $derived(shown.filter((rule) => rule.detector));
  const recording = $derived(inMode('detect').length);
  const filtered = $derived(Boolean(mode || search.trim()));
  const doubts = (rule: Rule) =>
    mistakes?.data?.filter((group) => group.rule === rule.id).length ?? 0;

  let changing = $state.raw<{ rule: Rule; mode: Mode; send: Send; plan: Schemas['Plan'] }>();
  let error = $state('');
  let done = $state('');

  async function change(rule: Rule, select: HTMLSelectElement) {
    const wanted = select.value as Mode;
    // It only changes after someone agreed.
    select.value = rule.mode;
    error = done = '';
    try {
      changing = { rule, mode: wanted, ...(await modeChange(rule.id, wanted)) };
    } catch (problem) {
      error = message(problem);
    }
  }

  const impact = async () => {
    const id = changing?.rule.id ?? '';
    const { settings } = await ask(api.GET('/api/v1/rules/{id}', { params: { path: { id } } }));
    const rule = { ...settings, mode: changing?.mode };
    const body = { app: null, settings: null, rule, yaml: null, since_hours: 24, limit: null };
    return ask(api.POST('/api/v1/replay', { body: { ...body, enforce: false, id: null } }));
  };
</script>

{#snippet row(rule: Rule)}
  {const open = $derived(doubts(rule))}
  <li class="flex flex-wrap items-start gap-x-4 gap-y-3 border-t p-4 first:border-t-0 sm:px-5">
    <RuleIcon detector={rule.detector} />
    <div class="min-w-0 flex-1 basis-64">
      <h3 class="font-semibold wrap-anywhere">
        {#if session.can('config:read')}
          <a
            href="/protection/rules/{encodeURIComponent(rule.id)}"
            class="hover:text-brand hover:underline"
            onclick={router.follow}>{rule.name}</a
          >
        {:else}{rule.name}{/if}
      </h3>
      {#if rule.detector || rule.note}
        <p class="wrap-anywhere text-muted-foreground">
          {rule.detector ? detectorAbout[rule.detector] : rule.note}
        </p>
      {/if}
      <p class="mt-1 text-xs/5 wrap-anywhere text-muted-foreground">
        <span class="font-mono">{rule.id}</span>
        · {rule.apps.join(', ') || 'All applications'} · {actionText(rule)}
        {#if rule.expires}
          · {rule.ended ? 'ended after' : 'until'} {rule.expires}
        {/if}
      </p>
      {#if open}
        <a
          href="/activity/false-positive"
          class="mt-2 inline-flex items-center gap-1.5 font-semibold text-warning hover:underline"
          onclick={router.follow}
        >
          <Flag class="size-4" aria-hidden="true" />
          {open === 1 ? '1 possible mistake' : `${open} possible mistakes`} to check
        </a>
      {/if}
    </div>
    <div class="flex items-center gap-4 max-sm:w-full max-sm:justify-between max-sm:pl-14">
      <p class="whitespace-nowrap sm:w-28 sm:text-right">
        <span class="font-semibold tabular-nums">
          {rule.hits == null ? 'Unknown' : formatNumber(rule.hits)}
        </span>
        <span class="text-xs/4 text-muted-foreground sm:block">
          {rule.hits === 1 ? 'match' : 'matches'} in 7 days
        </span>
      </p>
      {#if rule.ended}
        <span class="w-36 text-muted-foreground">Ended</span>
      {:else if mayWrite}
        <select
          class="field w-36"
          aria-label="What {rule.name} does"
          value={rule.mode}
          onchange={(event) => change(rule, event.currentTarget)}
        >
          {#each Object.entries(ruleModes) as [value, label] (value)}
            <option {value}>{label}</option>
          {/each}
        </select>
      {:else}
        <span class="w-24">{ruleModes[rule.mode]}</span>
      {/if}
    </div>
  </li>
{/snippet}

<Title
  text="Rules"
  about="What Rakitra WAF looks for in every request. A rule can block what it finds, or only record it."
>
  {#if mayWrite}
    <Button variant="outline" onclick={() => router.go('/protection/rules/_patch')}>
      Close a known hole
    </Button>
    <Button onclick={() => router.go('/protection/rules/_new')}>Add rule</Button>
  {/if}
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={rules} empty="No rules yet, so attacks are not recognized.">
  {#snippet children()}
    <div class="mb-4 flex flex-wrap items-center gap-3">
      <Choice
        label="What rules do"
        options={[
          { value: '', label: `All (${all.length})` },
          ...Object.entries(ruleModes).map(([value, label]) => ({
            value,
            label: `${label} (${inMode(value).length})`,
          })),
        ]}
        bind:value={mode}
      />
      <input
        type="search"
        class="field w-auto min-w-0 flex-1 basis-56"
        aria-label="Search rules"
        placeholder="Search name, ID, or CVE"
        bind:value={search}
      />
    </div>
    {#if recording && !mode}
      <p class="mb-4 text-muted-foreground">
        {recording === 1 ? '1 rule only records' : `${recording} rules only record`}, so what they
        find still gets through.
        {#if session.can('apps:read')}
          <a href="/protection/readiness" class="link" onclick={router.follow}>
            See which can start to block
          </a>
        {/if}
      </p>
    {/if}
    {#if shown.length === 0}
      <Card class="py-10 text-center text-muted-foreground">
        {search.trim() ? 'No rules match your search.' : 'No rules here.'}
      </Card>
    {/if}
    {#if custom.length || (!filtered && mayWrite)}
      <section class="mb-6" aria-labelledby="own">
        <h2 id="own" class="text-section-title font-semibold">Your own rules</h2>
        <p class="mb-3 text-muted-foreground">
          Made for your applications, for example to close a page or a known hole.
        </p>
        {#if custom.length}
          <ul class="rounded-card border bg-card">
            {#each custom as rule (rule.id)}{@render row(rule)}{/each}
          </ul>
        {:else}
          <Card class="flex flex-wrap items-center gap-4 border-dashed">
            <p class="min-w-0 flex-1 basis-64 text-muted-foreground">
              None yet, and that is fine. The built-in protection below works without them.
            </p>
            <Button variant="outline" onclick={() => router.go('/protection/rules/_new')}>
              Start from an example
            </Button>
          </Card>
        {/if}
      </section>
    {/if}
    {#if builtin.length}
      <section aria-labelledby="builtin">
        <h2 id="builtin" class="text-section-title font-semibold">Built-in protection</h2>
        <p class="mb-3 text-muted-foreground">
          Known kinds of attacks. How they are recognized is part of Rakitra WAF.
        </p>
        <ul class="rounded-card border bg-card">
          {#each builtin as rule (rule.id)}{@render row(rule)}{/each}
        </ul>
      </section>
    {/if}
  {/snippet}
</Load>
{#if changing}
  <Review
    title="{changing.rule.name}: {ruleModes[changing.mode]}"
    plan={changing.plan}
    send={changing.send}
    impact={session.can('replay') ? impact : undefined}
    onclose={() => (changing = undefined)}
    ondone={async (text) => {
      done = text;
      await rules.refresh();
    }}
  />
{/if}

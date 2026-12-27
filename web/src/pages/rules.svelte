<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W18 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { modeNames, type Mode } from '$lib/apps';
  import { badge } from '$lib/badges';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { actionNames, detectorNames, modeChange } from '$lib/rules';
  import { session } from '$lib/session.svelte';

  type Rule = Schemas['RuleSummary'];
  const rules = new Resource(() => ask(api.GET('/api/v1/rules')));
  let kind = $state<'all' | 'builtin' | 'custom'>('all');
  let search = $state('');
  let mode = $state<Mode | ''>('');
  const kinds = [
    ['all', 'All'],
    ['builtin', 'Built-in'],
    ['custom', 'Custom'],
  ] as const;
  const shown = $derived(
    (rules.data ?? []).filter((rule) => {
      const text = `${rule.id} ${rule.name} ${rule.note ?? ''}`.toLowerCase();
      return (
        (kind === 'all' || (kind === 'builtin') === Boolean(rule.detector)) &&
        (!mode || rule.mode === mode) &&
        text.includes(search.trim().toLowerCase())
      );
    }),
  );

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

<Title text="Rules" about="Checked from top to bottom on every request.">
  {#if session.can('config:write')}
    <Button variant="outline" onclick={() => router.go('/protection/rules/_patch')}>
      + Virtual patch
    </Button>
    <Button onclick={() => router.go('/protection/rules/_new')}>+ Rule</Button>
  {/if}
</Title>
<div class="mb-4 flex flex-wrap gap-2">
  <div role="group" aria-label="Rule type" class="flex gap-2">
    {#each kinds as [value, label] (value)}
      <Button
        variant={kind === value ? 'primary' : 'outline'}
        aria-pressed={kind === value}
        onclick={() => (kind = value)}>{label}</Button
      >
    {/each}
  </div>
  <input
    type="search"
    class="field w-auto flex-1 basis-48"
    aria-label="Search rules"
    placeholder="Search ID, name, or CVE"
    bind:value={search}
  />
  <select class="field w-auto" aria-label="Mode" bind:value={mode}>
    <option value="">All modes</option>
    {#each Object.entries(modeNames) as [value, label] (value)}<option {value}>{label}</option>{/each}
  </select>
</div>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={rules} empty="No rules yet, so attacks are not recognized.">
  {#snippet children()}
    {#if shown.length === 0}
      <p class="text-muted-foreground">No rules match your search.</p>
    {:else}
      <table class="table">
        <thead>
          <tr>
            <th>Name</th><th>Application</th><th>On match</th><th>Mode</th><th>Hits 7 days</th>
          </tr>
        </thead>
        <tbody>
          {#each shown as rule (rule.id)}
            <tr>
              <td>
                {#if session.can('config:read')}
                  <a
                    href="/protection/rules/{rule.id}"
                    class="link font-semibold"
                    onclick={router.follow}>{rule.name}</a
                  >
                {:else}<strong>{rule.name}</strong>{/if}
                <br /><span class="font-mono text-xs/4">{rule.id}</span>
                {#if rule.detector && detectorNames[rule.detector] !== rule.name}
                  <span class="text-muted-foreground">{detectorNames[rule.detector]}</span>
                {/if}
                {#if rule.note}<span class="text-muted-foreground">{rule.note}</span>{/if}
              </td>
              <td data-label="Application">{rule.apps.join(', ') || 'All'}</td>
              <td data-label="On match">
                {rule.action === 'score' ? `Score ${rule.score}` : actionNames[rule.action]}
              </td>
              <td data-label="Mode">
                {#if rule.ended}<Badge name="expired" /><br />
                {:else if !session.can('config:write')}<Badge name={badge(rule.mode)} /><br />{/if}
                {#if rule.expires}
                  <span class="text-muted-foreground">until {rule.expires}</span><br />
                {/if}
                {#if session.can('config:write')}
                  <select
                    class="field w-auto"
                    aria-label="Mode {rule.id}"
                    value={rule.mode}
                    onchange={(event) => change(rule, event.currentTarget)}
                  >
                    {#each Object.entries(modeNames) as [value, label] (value)}
                      <option {value}>{label}</option>
                    {/each}
                  </select>
                {/if}
              </td>
              <td data-label="Hits 7 days">
                {rule.hits == null ? 'unknown' : formatNumber(rule.hits)}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/snippet}
</Load>
{#if changing}
  <Review
    title="{changing.rule.id}: {modeNames[changing.mode]}"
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

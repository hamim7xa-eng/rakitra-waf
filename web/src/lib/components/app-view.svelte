<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { certificateText, healthy, noExtras, type Settings } from '$lib/apps';
  import { badge } from '$lib/badges';
  import AppBlock from '$lib/components/app-block.svelte';
  import AppApi from '$lib/components/app-api.svelte';
  import AppBot from '$lib/components/app-bot.svelte';
  import AppGate from '$lib/components/app-gate.svelte';
  import AppLimits from '$lib/components/app-limits.svelte';
  import AppCheck from '$lib/components/app-check.svelte';
  import AppDetection from '$lib/components/app-detection.svelte';
  import AppMode from '$lib/components/app-mode.svelte';
  import AppNew from '$lib/components/app-new.svelte';
  import AppProxy from '$lib/components/app-proxy.svelte';
  import AppTls from '$lib/components/app-tls.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { cn } from '$lib/utils';

  let { name, tab }: { name: string; tab: string } = $props();
  const base = $derived(`/apps/${encodeURIComponent(name)}`);
  const params = $derived({ path: { name } });
  const mayRead = $derived(session.can('config:read'));
  const mayWrite = $derived(session.can('config:write'));
  const tabs = $derived([
    ['', 'Overview'],
    ...(mayRead
      ? [
          ['proxy', 'Proxy'],
          ['tls', 'TLS'],
          ['detection', 'Detection'],
          ['limits', 'Limits'],
          ['bot', 'Bot'],
          ['access', 'Access'],
          ['api', 'API'],
          ['blocking', 'Block page'],
        ]
      : []),
  ]);

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const app = $derived(apps.data?.find((item) => item.name === name));
  $effect(() => {
    const timer = setInterval(apps.refresh, 10_000);
    return () => clearInterval(timer);
  });
  const readiness = new Resource(() => ask(api.GET('/api/v1/readiness')));
  const advice = $derived(readiness.data?.filter((item) => item.app === name) ?? []);

  let detail = $state.raw<Schemas['AppDetail']>();
  /** Kept while someone looks at other tabs. */
  let draft = $state<Settings>();
  let extras = $state(noExtras());
  /** Fields that keep their own text start again when this changes. */
  let round = $state(0);
  let note = $state('');
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');
  let done = $state('');
  let copying = $state(false);
  let removing = $state(false);
  const changed = $derived(
    draft !== undefined &&
      (extras.logo !== null ||
        Object.values(extras.secrets).some(Boolean) ||
        JSON.stringify(draft) !== JSON.stringify(detail?.settings)),
  );

  async function load() {
    if (!mayRead) return;
    try {
      detail = await ask(api.GET('/api/v1/apps/{name}', { params }));
      reset();
    } catch (problem) {
      error = message(problem);
    }
  }
  void load();

  function reset() {
    draft = structuredClone(detail?.settings) as Settings;
    extras = noExtras();
    note = error = '';
    round += 1;
  }

  const send: Send = (step) => {
    const settings = $state.snapshot(draft) as Settings;
    const more = { profile: null, ...$state.snapshot(extras) };
    const body = { settings, ...more, revision: detail?.revision ?? null, note, ...step };
    return ask(api.POST('/api/v1/apps/{name}', { params, body }));
  };

  const impact = () =>
    ask(
      api.POST('/api/v1/replay', {
        body: {
          app: name,
          // A new certificate is not on the server yet, and does not matter here.
          settings: { ...($state.snapshot(draft) as Settings), tls: detail?.settings.tls ?? null },
          rule: null,
          yaml: null,
          since_hours: 24,
          limit: null,
          enforce: false,
          id: null,
        },
      }),
    );

  async function preview(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = done = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  async function finish(text: string) {
    done = text;
    // The key is not needed any longer, also when the settings cannot be loaded again.
    extras = noExtras();
    await Promise.all([apps.refresh(), readiness.refresh(), load()]);
  }

  async function remove() {
    const body = { dry_run: false, accept_loosening: false };
    await ask(api.POST('/api/v1/apps/{name}/remove', { params, body }));
    router.go('/apps');
  }
</script>

<a href="/apps" class="link" onclick={router.follow}>All applications</a>
<Title text={name} about={app?.domains.join(', ')}>
  {#if app}
    <span class="self-center">
      <Badge name={healthy(app) === 0 ? 'offline' : badge(app.mode)} />
    </span>
  {/if}
  {#if mayWrite && detail}
    <Button variant="outline" onclick={() => (copying = true)}>Duplicate</Button>
    <Button variant="outline" onclick={() => (removing = true)}>Delete</Button>
  {/if}
</Title>
<nav aria-label="Application sections" class="mb-4 overflow-x-auto border-b">
  <ul class="flex gap-6">
    {#each tabs as [path, label] (path)}
      <li>
        <a
          href={path ? `${base}/${path}` : base}
          onclick={router.follow}
          aria-current={tab === path ? 'page' : undefined}
          class={cn(
            'block border-b-2 border-transparent py-2 whitespace-nowrap hover:text-brand',
            tab === path && 'border-brand font-semibold text-brand',
          )}>{label}</a
        >
      </li>
    {/each}
  </ul>
</nav>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error && !(changed && tab)}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}

{#if !tab}
  <Load resource={apps}>
    {#snippet children()}
      {#if !app}
        <p>This application does not exist.</p>
      {:else}
        <div class="space-y-4">
          {#key `${app.mode} ${app.paused_until}`}<AppMode {app} ondone={finish} />{/key}
          {#if mayWrite}<AppCheck {name} />{/if}
          <Card>
            <h2 class="mb-3 text-section-title font-semibold">Status</h2>
            <dl class="grid gap-4 sm:grid-cols-2">
              <div>
                <dt class="text-muted-foreground">Healthy upstreams</dt>
                <dd>
                  {healthy(app)}/{app.upstreams.length}
                  {#each app.upstreams.filter((item) => !item.healthy) as item (item.address)}
                    <br /><span class="font-mono text-xs/4 text-danger">✕ {item.address}</span>
                  {/each}
                </dd>
              </div>
              <div>
                <dt class="text-muted-foreground">Certificate</dt>
                <dd>{certificateText(app)}</dd>
              </div>
            </dl>
          </Card>
          <Card>
            <h2 class="mb-3 text-section-title font-semibold">Ready to block?</h2>
            {#if readiness.error}
              <p class="text-danger">{readiness.error}</p>
            {:else if app.mode === 'off'}
              <p class="text-muted-foreground">Protection is off, so nothing is being observed.</p>
            {:else if advice.length === 0}
              <p class="text-muted-foreground">No rules are in record-only mode.</p>
            {:else}
              <ul class="space-y-2">
                {#each advice as item (item.rule)}
                  <li>
                    <Badge name={badge(item.state)} />
                    {item.name}: {item.why} ({formatNumber(item.requests)} request)
                  </li>
                {/each}
              </ul>
            {/if}
          </Card>
          {#if session.can('events:read')}
            <Card>
              <h2 class="mb-3 text-section-title font-semibold">Latest events</h2>
              {#await ask(api.POST( '/api/v1/events/search', { body: { app: name, rule: null, category: null, client: null, action: null, since_hours: null, after: null, limit: 10 } }, ))}
                <p role="status" class="text-muted-foreground">Loading…</p>
              {:then events}
                {#if events.length === 0}
                  <p class="text-muted-foreground">None yet.</p>
                {/if}
                <ul class="space-y-2">
                  {#each events as event (event.id)}
                    <li class="wrap-anywhere">
                      <Badge name={badge(event.action)} />
                      {formatTime(event.time)}
                      <span class="font-mono text-xs/4">{event.method} {event.path}</span>
                    </li>
                  {/each}
                </ul>
              {:catch problem}
                <p class="text-danger">{message(problem)}</p>
              {/await}
            </Card>
          {/if}
        </div>
      {/if}
    {/snippet}
  </Load>
{:else if draft && detail && mayRead}
  <form onsubmit={preview}>
    <fieldset disabled={!mayWrite} class="min-w-0 space-y-4">
      {#key round}
        {#if tab === 'proxy'}
          <AppProxy bind:settings={draft} {app} />
        {:else if tab === 'tls'}
          <AppTls bind:settings={draft} bind:extras {app} />
        {:else if tab === 'detection'}
          <AppDetection bind:settings={draft} rules={detail.rules} />
        {:else if tab === 'limits'}
          <AppLimits bind:settings={draft} {name} />
        {:else if tab === 'bot'}
          <AppBot bind:settings={draft} bind:extras />
        {:else if tab === 'access'}
          <AppGate bind:settings={draft} bind:extras />
        {:else if tab === 'api'}
          <AppApi bind:settings={draft} {name} />
        {:else if tab === 'blocking'}
          <AppBlock bind:settings={draft} bind:extras />
        {:else}
          <p>This section does not exist.</p>
        {/if}
      {/key}
    </fieldset>
    {#if !mayWrite}
      <p class="mt-4 text-muted-foreground">Changing settings requires the Admin role.</p>
    {:else if changed}
      <Card class="sticky bottom-0 mt-4 space-y-3 p-4">
        {#if error}
          <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
        {/if}
        <div class="flex flex-wrap items-end gap-3">
          <Field label="Change note" class="min-w-40 flex-1" bind:value={note} />
          <Button variant="outline" onclick={reset}>Discard</Button>
          <Button type="submit" disabled={busy}>Review changes</Button>
        </div>
      </Card>
    {/if}
  </form>
{/if}

{#if plan}
  <Review
    title="Edit application {name}"
    {plan}
    {send}
    impact={session.can('replay') ? impact : undefined}
    onclose={() => (plan = undefined)}
    ondone={finish}
  />
{/if}
{#if copying && detail}
  <AppNew base={detail.settings as Settings} onclose={() => (copying = false)} />
{/if}
{#if removing}
  <Confirm
    title="Delete application {name}"
    action="Delete"
    {name}
    onclose={() => (removing = false)}
    onconfirm={remove}
  >
    <p>
      Visitors to {app?.domains.join(', ')} are refused immediately. Rules that apply only to this
      application are deleted too. You can still restore everything from Settings, Configuration.
    </p>
  </Confirm>
{/if}

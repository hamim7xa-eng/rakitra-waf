<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W04 -->
<script lang="ts">
  import Search from '@lucide/svelte/icons/search';
  import Shield from '@lucide/svelte/icons/shield';
  import { api, ask, type Schemas } from '$lib/api/client';
  import { certificateText, healthy, newApp, rate } from '$lib/apps';
  import { badge } from '$lib/badges';
  import AppIcon from '$lib/components/app-icon.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';
  import { said } from '$lib/server-text';

  type App = Schemas['App'];
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  $effect(() => {
    const timer = setInterval(apps.refresh, 10_000);
    return () => clearInterval(timer);
  });

  let search = $state('');
  let status = $state('all');
  const certificate = ({ certificate: item }: App) =>
    item && (item.error || item.days_left == null || item.days_left < 14);
  const troubled = (app: App) =>
    app.mode === 'off' || healthy(app) < app.upstreams.length || !!certificate(app);
  const shown = $derived(
    (apps.data ?? []).filter(
      (app) =>
        [app.name, ...app.domains].some((text) => text.includes(search.trim().toLowerCase())) &&
        (status === 'all' || (status === 'attention' ? troubled(app) : app.mode === status)),
    ),
  );
  const mayAdd = $derived(session.can('config:write'));
</script>

{#snippet fact(label: string, value: string, bad = false)}
  <div class="min-w-0">
    <dt class="text-xs/4 text-muted-foreground">{label}</dt>
    <dd class={['font-semibold wrap-anywhere tabular-nums', bad && 'text-danger']}>{value}</dd>
  </div>
{/snippet}

<Title text={t('Applications')} about={t('The websites and APIs that Rakitra WAF protects.')}>
  {#if mayAdd && apps.data?.length}
    <Button onclick={() => router.go(newApp)}>{t('+ Add application')}</Button>
  {/if}
</Title>
<Load resource={apps}>
  {#snippet children(list)}
    {#if list.length === 0}
      <Card class="mx-auto max-w-2xl px-6 py-12 text-center">
        <span class="mx-auto grid size-14 place-items-center rounded-full bg-brand/10 text-brand">
          <Shield class="size-7" aria-hidden="true" />
        </span>
        <h2 class="mt-4 text-section-title font-semibold">{t('Protect your first application')}</h2>
        <p class="mx-auto mt-2 max-w-md text-muted-foreground">
          {t('Any website or API that visitors reach over HTTP works, in any language or framework. You need its domain and the address where it runs.')}
        </p>
        {#if mayAdd}
          <Button class="mt-6" onclick={() => router.go(newApp)}>{t('+ Add application')}</Button>
        {:else}
          <p class="mt-6">{t('Ask someone with the Admin role to add one.')}</p>
        {/if}
      </Card>
    {:else}
      <div class="mb-4 flex flex-wrap items-center gap-3">
        <div class="relative min-w-0 flex-1 basis-60">
          <Search
            class="pointer-events-none absolute top-3 left-3 size-4 text-muted-foreground"
            aria-hidden="true"
          />
          <input
            type="search"
            class="field pl-9"
            aria-label={t('Search applications')}
            placeholder={t('Search by name or domain')}
            bind:value={search}
          />
        </div>
        <Choice
          label={t('Show')}
          options={[
            { value: 'all', label: t('All') },
            { value: 'block', label: t('Protect') },
            { value: 'detect', label: t('Detect') },
            { value: 'attention', label: t('Needs attention') },
          ]}
          bind:value={status}
        />
      </div>
      <ul class="grid gap-4 lg:grid-cols-2">
        {#each shown as app (app.name)}
          <li
            class="relative rounded-card border bg-card p-5 transition-colors focus-within:border-brand hover:border-brand"
          >
            <div class="flex items-start gap-3">
              <AppIcon name={app.name} />
              <div class="min-w-0 flex-1">
                <!-- The link covers the whole card. -->
                <a
                  href="/apps/{app.name}"
                  class="text-base/6 font-semibold wrap-anywhere after:absolute after:inset-0"
                  onclick={router.follow}>{app.name}</a
                >
                <p class="truncate text-muted-foreground" title={app.domains.join(', ')}>
                  {app.domains.join(', ')}
                </p>
              </div>
              <Badge name={healthy(app) === 0 ? 'offline' : badge(app.mode)} />
            </div>
            <dl class="mt-5 grid grid-cols-2 gap-4 sm:grid-cols-4">
              {@render fact(t('Requests now'), `${formatNumber(rate(app.requests_per_second))}/s`)}
              {@render fact(t('Blocked, 24 hours'), formatNumber(app.blocked))}
              {@render fact(
                t('Servers online'),
                t('{app} of {count}', { app: healthy(app), count: app.upstreams.length }),
                healthy(app) < app.upstreams.length,
              )}
              {@render fact(t('Certificate'), certificateText(app), !!certificate(app))}
            </dl>
            {#if app.paused_until}
              <p class="mt-4 text-warning">{t('⚠ Protection is off until {paused_until}.', { paused_until: formatTime(app.paused_until) })}</p>
            {/if}
            {#each app.upstreams.filter((item) => !item.healthy) as item (item.address)}
              <p class="mt-4 text-danger">
                <Say text={t('✕ <code>{address}</code> does not respond.')} values={{ address: item.address }} />
              </p>
            {/each}
            {#if app.certificate?.error}
              <p class="mt-4 wrap-anywhere text-danger">✕ {said(app.certificate.error)}</p>
            {/if}
          </li>
        {:else}
          <li class="py-10 text-center text-muted-foreground lg:col-span-2">
            {t('No application matches. Try another word or choose All.')}
          </li>
        {/each}
      </ul>
    {/if}
  {/snippet}
</Load>

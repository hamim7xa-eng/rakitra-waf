<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W03 -->
<script lang="ts">
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Eye from '@lucide/svelte/icons/eye';
  import ShieldCheck from '@lucide/svelte/icons/shield-check';
  import ShieldOff from '@lucide/svelte/icons/shield-off';
  import { api, ask, type Schemas } from '$lib/api/client';
  import { healthy, newApp, rate } from '$lib/apps';
  import { badge } from '$lib/badges';
  import Advice from '$lib/components/advice.svelte';
  import KeyFigures from '$lib/components/key-figures.svelte';
  import LatestAttacks from '$lib/components/latest-attacks.svelte';
  import LiveTraffic from '$lib/components/live-traffic.svelte';
  import Ranking from '$lib/components/ranking.svelte';
  import TrafficCharts from '$lib/components/traffic-charts.svelte';
  import TrafficOrigins from '$lib/components/traffic-origins.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Live } from '$lib/live.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { categoryNames, eventsPath, periods } from '$lib/statistics';
  import { n, t } from '$lib/i18n';

  type App = Schemas['App'];

  let period = $state('24');
  const health = new Resource(() => ask(api.GET('/api/v1/health')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const reviews = new Resource(async () => {
    const [groups, rules] = await Promise.all([
      ask(api.GET('/api/v1/false-positives')),
      ask(api.GET('/api/v1/readiness')),
    ]);
    return { groups: groups.length, ready: rules.filter((rule) => rule.state === 'ready').length };
  });
  const statistics = new Resource(() =>
    ask(api.GET('/api/v1/statistics', { params: { query: { hours: Number(period) } } })),
  );

  const audience = new Resource(() =>
    ask(api.GET('/api/v1/statistics/audience', { params: { query: { hours: Number(period) } } })),
  );
  const events = new Resource(async () => {
    const all = { action: null, app: null, category: null, client: null, incident: null, country: null, rule: null, after: null };
    const body = { ...all, since_hours: 24, limit: 6 };
    const list = await ask(api.POST('/api/v1/events/search', { body }));
    announce(list);
    return list;
  });
  const live = new Live();

  // Events that arrive while the page is open flash on the map.
  type Ping = { key: number; country: string; blocked: boolean };
  let pings = $state.raw<Ping[]>([]);
  let newest: number | undefined;
  function announce(list: Schemas['Event'][]) {
    const known = newest;
    newest = Math.max(known ?? 0, ...list.map((event) => event.number));
    if (known === undefined) return;
    const added = list.filter((event) => event.number > known);
    pings = [
      ...pings,
      ...added.flatMap(({ number, country, action }) =>
        country ? [{ key: number, country, blocked: action === 'blocked' }] : [],
      ),
    ];
  }

  let visibility = $state<DocumentVisibilityState>('visible');
  const visible = $derived(visibility !== 'hidden');
  /** Repeats while someone can see the page, and catches up when they come back. */
  function every(seconds: number, resources: { refresh: () => Promise<void> }[]) {
    let last = Date.now();
    $effect(() => {
      if (!visible) return;
      const refresh = () => {
        last = Date.now();
        for (const resource of resources) void resource.refresh();
      };
      if (Date.now() - last > seconds * 1000) refresh();
      const timer = setInterval(refresh, seconds * 1000);
      return () => clearInterval(timer);
    });
  }
  every(3, [events]);
  every(10, [health, apps, reviews, statistics]);
  every(30, [audience]);
  $effect(() => {
    if (!visible) return;
    live.open('');
    return () => live.close();
  });

  const isDown = (app: App) => healthy(app) === 0;
  const page = (app: App) => `/apps/${app.name}`;

  /** The most urgent first. */
  const tasks = $derived.by(() => {
    const list = apps.data ?? [];
    const { groups = 0, ready = 0 } = reviews.data ?? {};
    const expiring = list.filter((app) => (app.certificate?.days_left ?? 99) < 14);
    return [
      ...list.filter(isDown).map((app) => ({
        text: t('✕ Upstream for {name} is not responding', { name: app.name }),
        action: t('Check'),
        path: page(app),
      })),
      ...expiring.map((app) => {
        const days = app.certificate?.days_left ?? 0;
        const { name } = app;
        const text =
          days < 0
            ? t('⚠ Certificate for {name} has expired', { name })
            : n(days, '⚠ Certificate for {name} expires in 1 day', '⚠ Certificate for {name} expires in {count} days', { name });
        return { text, action: t('Renew'), path: page(app) };
      }),
      ...(groups
        ? [
            {
              text: t('⚑ Possibly blocked by mistake: {count}', { count: formatNumber(groups) }),
              action: t('Review'),
              path: '/activity/false-positive',
            },
          ]
        : []),
      ...(ready
        ? [
            {
              text: t('✓ Rules ready to block: {count}', { count: formatNumber(ready) }),
              action: t('View'),
              path: '/protection/readiness',
            },
          ]
        : []),
    ];
  });

  /** The worst state of any application. */
  const overall = $derived.by(() => {
    const list = apps.data ?? [];
    const count = (mode: string) => list.filter((app) => app.mode === mode).length;
    const [down, off, detect] = [list.filter(isDown).length, count('off'), count('detect')];
    if (health.error) return { icon: CircleX, text: t('Server disconnected'), color: 'text-danger' };
    if (down) return { icon: CircleX, text: t('Applications offline: {down}', { down }), color: 'text-danger' };
    if (off)
      return { icon: ShieldOff, text: t('Applications without protection: {off}', { off }), color: 'text-warning' };
    if (detect)
      return { icon: Eye, text: t('Applications in detect only: {detect}', { detect }), color: 'text-warning' };
    return { icon: ShieldCheck, text: t('Everything is protected'), color: 'text-success' };
  });

  const statusNames: Record<string, string> = {
    '200': 'OK',
    '301': t('Moved permanently'),
    '302': t('Found#http'),
    '304': t('Not modified'),
    '401': t('Not signed in'),
    '403': t('Forbidden'),
    '404': t('Not found'),
    '429': t('Too many requests'),
    '500': t('Server error'),
    '502': t('Bad gateway'),
    '503': t('Unavailable'),
    '504': t('Gateway timeout'),
  };
  const statusName = (code: string) => statusNames[code];
  const top = (list: Schemas['Counted'][], note?: (name: string) => string | undefined) =>
    list
      .slice(0, 5)
      .map((item) => ({
        key: item.name,
        name: item.name,
        note: note?.(item.name),
        count: item.requests,
      }));

  function duration(seconds: number): string {
    const minutes = Math.floor(seconds / 60);
    if (minutes < 1) return t('less than 1 minute');
    if (minutes < 60) return t('{minutes} min', { minutes });
    const hours = Math.floor(minutes / 60);
    return hours < 24 ? t('{hours} h', { hours }) : t('{days} d', { days: Math.floor(hours / 24) });
  }
</script>

<svelte:document bind:visibilityState={visibility} />

<Title text={t('Home')}>
  <!-- Countries and visitors are counted by the hour, so an hour is only on the statistics page. -->
  <Choice
    label={t('Time range')}
    options={periods.slice(1)}
    bind:value={period}
    onchange={() => {
      void statistics.refresh();
      void audience.refresh();
    }}
  />
  {#if session.can('config:write')}
    <Button onclick={() => router.go(newApp)}>{t('+ Application')}</Button>
  {/if}
</Title>
<div class="space-y-4">
  <Load resource={health}>
    {#snippet children(data)}
      {#if data.apps === 0}
        <Card class="space-y-4 text-center">
          <p>{t('No applications are protected yet.')}</p>
          {#if session.can('config:write')}
            <Button onclick={() => router.go(newApp)}>{t('Add your first application')}</Button>
          {/if}
        </Card>
      {:else if apps.data}
        <Card class="flex flex-wrap items-center justify-between gap-x-6 gap-y-1 py-3">
          <p class="flex items-center gap-2 font-semibold">
            <overall.icon class={['size-4 shrink-0', overall.color]} aria-hidden="true" />
            {overall.text}
          </p>
          <p class="text-xs/5 text-muted-foreground">
            {t('Applications: {apps} · Needs attention: {count} · Uptime: {uptime_seconds} · Version {version}', { apps: data.apps, count: tasks.length, uptime_seconds: duration(
              data.uptime_seconds,
            ), version: data.version })}
          </p>
        </Card>
      {/if}
    {/snippet}
  </Load>
  {#if health.data?.apps !== 0}
    <Advice eager />
    <Load resource={statistics}>
      {#snippet children(data)}
        <KeyFigures {data} audience={audience.data} />
      {/snippet}
    </Load>
    <div class="grid gap-4 xl:grid-cols-[1fr_340px]">
      <Load resource={audience}>
        {#snippet children(data)}
          <TrafficOrigins
            hours={Number(period)}
            {data}
            {pings}
            onpinged={(key) => (pings = pings.filter((ping) => ping.key !== key))}
          />
        {/snippet}
      </Load>
      <div class="flex min-w-0 flex-col gap-4">
        <LiveTraffic {live} />
        <Load resource={events}>
          {#snippet children(list)}<LatestAttacks events={list} />{/snippet}
        </Load>
      </div>
    </div>
    <div class="grid gap-4 xl:grid-cols-[1fr_340px]">
      {#if statistics.data}<TrafficCharts data={statistics.data} />{/if}
      <Card class="min-w-0">
        <h2 class="mb-4 text-section-title font-semibold">{t('To do')}</h2>
        <Load resource={reviews}>
          {#snippet children()}
            <ul class="space-y-2">
              {#each tasks.slice(0, 5) as task (task.text)}
                <li class="flex items-center gap-3">
                  <span class="min-w-0 flex-1 wrap-anywhere">{task.text}</span>
                  <Button
                    variant="outline"
                    aria-label="{task.action}: {task.text}"
                    onclick={() => router.go(task.path)}>{task.action}</Button
                  >
                </li>
              {:else}
                <li class="text-muted-foreground">{t('Nothing.')}</li>
              {/each}
            </ul>
          {/snippet}
        </Load>
      </Card>
    </div>
    <div class="grid gap-4 lg:grid-cols-2 xl:grid-cols-3">
      {#if statistics.data}
        <Ranking
          title={t('Top attacks')}
          items={statistics.data.categories.slice(0, 5).map((item) => ({
            key: item.name,
            name: categoryNames[item.name] ?? item.name,
            count: item.events,
            path: eventsPath({ category: item.name, hours: Number(period) }),
          }))}
        />
      {/if}
      {#if audience.data}
        <Ranking title={t('Response status')} series={1} items={top(audience.data.statuses, statusName)} />
        <Ranking
          title={t('Popular pages')}
          series={1}
          code
          items={audience.data.pages.slice(0, 5).map((item) => ({
            key: `${item.app} ${item.path}`,
            name: item.path,
            note: item.app,
            count: item.requests,
          }))}
        />
        <Ranking
          title={t('Referring sites')}
          series={1}
          items={top(audience.data.referrers)}
          empty={t('No visitor came from another site.')}
        />
        <Ranking title={t('Browsers and clients')} series={1} items={top(audience.data.browsers)} />
        <Ranking title={t('Operating systems')} series={1} items={top(audience.data.systems)} />
      {/if}
    </div>
    <Load resource={apps}>
      {#snippet children(list)}
        <h2 class="pt-2 text-section-title font-semibold">{t('Applications')}</h2>
        <table class="table">
          <thead>
            <tr><th>{t('Name')}</th><th>{t('Status')}</th><th>{t('RPS')}</th><th>{t('Blocked 24 h')}</th><th>{t('Upstream')}</th></tr>
          </thead>
          <tbody>
            {#each list as app (app.name)}
              <tr>
                <td><a href={page(app)} class="link font-semibold" onclick={router.follow}>{app.name}</a></td>
                <td data-label={t('Status')}><Badge name={isDown(app) ? 'offline' : badge(app.mode)} /></td>
                <td data-label={t('RPS')}>{formatNumber(rate(app.requests_per_second))}</td>
                <td data-label={t('Blocked 24 h')}>{formatNumber(app.blocked)}</td>
                <td data-label={t('Upstream')}>{healthy(app)}/{app.upstreams.length}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </Load>
  {/if}
</div>

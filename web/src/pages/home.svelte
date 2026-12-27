<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W03 -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import { healthy, newApp, rate } from '$lib/apps';
  import { badge } from '$lib/badges';
  import Ranking from '$lib/components/ranking.svelte';
  import TrafficCharts from '$lib/components/traffic-charts.svelte';
  import TrafficTotals from '$lib/components/traffic-totals.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { categoryNames, eventsPath, periods } from '$lib/statistics';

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

  $effect(() => {
    const timer = setInterval(() => {
      for (const resource of [health, apps, reviews, statistics]) void resource.refresh();
    }, 10_000);
    return () => clearInterval(timer);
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
        text: `✕ Upstream for ${app.name} is not responding`,
        action: 'Check',
        path: page(app),
      })),
      ...expiring.map((app) => {
        const days = app.certificate?.days_left ?? 0;
        const left = days < 0 ? 'has expired' : `expires in ${days} days`;
        return { text: `⚠ Certificate for ${app.name} ${left}`, action: 'Renew', path: page(app) };
      }),
      ...(groups
        ? [
            {
              text: `⚑ Possible false positive groups: ${formatNumber(groups)}`,
              action: 'Review',
              path: '/activity/false-positive',
            },
          ]
        : []),
      ...(ready
        ? [
            {
              text: `✓ Rules ready to block: ${formatNumber(ready)}`,
              action: 'View',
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
    if (health.error) return { symbol: '✕', text: 'Server disconnected', color: 'text-danger' };
    if (down) return { symbol: '✕', text: `Applications offline: ${down}`, color: 'text-danger' };
    if (off)
      return { symbol: '○', text: `Applications without protection: ${off}`, color: 'text-warning' };
    if (detect)
      return { symbol: '◐', text: `Applications in detect only: ${detect}`, color: 'text-warning' };
    return { symbol: '●', text: 'Everything is protected', color: 'text-success' };
  });

  function duration(seconds: number): string {
    const minutes = Math.floor(seconds / 60);
    if (minutes < 1) return 'less than 1 minute';
    if (minutes < 60) return `${minutes} min`;
    const hours = Math.floor(minutes / 60);
    return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
  }
</script>

<Title text="Home">
  <!-- 30 days are on the page with the statistics. -->
  <Choice
    label="Time range"
    options={periods.slice(0, 3)}
    bind:value={period}
    onchange={statistics.refresh}
  />
  {#if session.can('config:write')}
    <Button onclick={() => router.go(newApp)}>+ Application</Button>
  {/if}
</Title>
<div class="space-y-4">
  <Load resource={health}>
    {#snippet children(data)}
      {#if data.apps === 0}
        <Card class="space-y-4 text-center">
          <p>No applications are protected yet.</p>
          {#if session.can('config:write')}
            <Button onclick={() => router.go(newApp)}>Add your first application</Button>
          {/if}
        </Card>
      {:else if apps.data}
        <Card class="flex flex-wrap items-baseline gap-x-4 gap-y-1">
          <p class="text-section-title font-semibold">
            <span class={overall.color} aria-hidden="true">{overall.symbol}</span>
            {overall.text}
          </p>
          <p class="text-muted-foreground">
            Applications: {data.apps} · Needs attention: {tasks.length} · Uptime: {duration(
              data.uptime_seconds,
            )} · version {data.version}
          </p>
        </Card>
      {/if}
    {/snippet}
  </Load>
  {#if health.data?.apps !== 0}
    <Load resource={statistics}>
      {#snippet children(data)}
        <TrafficTotals {data} />
        <TrafficCharts {data} />
      {/snippet}
    </Load>
    <div class="grid gap-4 lg:grid-cols-2">
      <Card class="min-w-0">
        <h2 class="mb-4 text-section-title font-semibold">To do</h2>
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
                <li class="text-muted-foreground">Nothing.</li>
              {/each}
            </ul>
          {/snippet}
        </Load>
      </Card>
      {#if statistics.data}
        <Ranking
          title="Top attacks"
          items={statistics.data.categories.slice(0, 5).map((item) => ({
            key: item.name,
            name: categoryNames[item.name] ?? item.name,
            count: item.events,
            path: eventsPath({ category: item.name, hours: Number(period) }),
          }))}
        />
      {/if}
    </div>
    <Load resource={apps}>
      {#snippet children(list)}
        <h2 class="pt-2 text-section-title font-semibold">Applications</h2>
        <table class="table">
          <thead>
            <tr><th>Name</th><th>Status</th><th>RPS</th><th>Blocked 24 h</th><th>Upstream</th></tr>
          </thead>
          <tbody>
            {#each list as app (app.name)}
              <tr>
                <td><a href={page(app)} class="link font-semibold" onclick={router.follow}>{app.name}</a></td>
                <td data-label="Status"><Badge name={isDown(app) ? 'offline' : badge(app.mode)} /></td>
                <td data-label="RPS">{formatNumber(rate(app.requests_per_second))}</td>
                <td data-label="Blocked 24 h">{formatNumber(app.blocked)}</td>
                <td data-label="Upstream">{healthy(app)}/{app.upstreams.length}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/snippet}
    </Load>
  {/if}
</div>

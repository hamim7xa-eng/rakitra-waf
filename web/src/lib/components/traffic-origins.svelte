<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import WorldMap from '$lib/components/world-map.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import { formatNumber } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { countryName, eventsPath, share, short } from '$lib/statistics';
  import { n, t } from '$lib/i18n';

  type Props = {
    data: Schemas['Audience'];
    /** How far back the numbers go. */
    hours: number;
    pings: { key: number; country: string; blocked: boolean }[];
    onpinged: (key: number) => void;
  };
  let { data, hours, pings, onpinged }: Props = $props();

  const SHOWN = 8;
  let kind = $state('requests');
  let chosen = $state<string>();
  const blocked = $derived(kind === 'blocked');
  const series = $derived(blocked ? 2 : 1);

  const all = $derived(
    data.countries
      .map((item) => ({ code: item.name, count: blocked ? item.blocked : item.requests }))
      .filter((item) => item.count > 0)
      .sort((a, b) => b.count - a.count),
  );
  const known = $derived(all.filter((item) => item.code));
  const unknown = $derived(all.find((item) => !item.code)?.count ?? 0);
  const total = $derived(all.reduce((sum, item) => sum + item.count, 0));
  const most = $derived(Math.max(1, ...known.map((item) => item.count)));
  const dimmed = $derived(known.slice(0, SHOWN).some((item) => item.code === chosen));
  /** The attacks from a country. Ordinary requests are only counted. */
  const events = (country: string) =>
    eventsPath({ country, action: blocked ? 'blocked' : undefined, hours });
  const counts = $derived(new Map(known.map((item) => [item.code, item.count])));
</script>

<Card class="flex min-w-0 flex-col" style="--series: var(--series-{series})">
  <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-section-title font-semibold">{t('Where traffic comes from')}</h2>
      <p class="text-muted-foreground">
        {n(known.length, '1 country', '{count} countries')}{#if unknown}
          {t('· {unknown} from unknown locations', { unknown: short(unknown) })}{/if}
      </p>
    </div>
    <Choice
      label={t('Show on the map')}
      options={[
        { value: 'requests', label: t('Access') },
        { value: 'blocked', label: t('Blocked') },
      ]}
      bind:value={kind}
    />
  </div>
  <div class="flex flex-1 flex-col justify-between gap-6">
    <div class="relative min-w-0">
      <WorldMap
        {counts}
        unit={blocked ? t('blocked') : t('requests')}
        {series}
        nameOf={countryName}
        {pings}
        {onpinged}
        onopen={(code) => router.go(events(code))}
        bind:chosen
      />
      {#if !data.country_database}
        <div class="absolute inset-0 grid place-items-center p-4">
          <p class="max-w-xs rounded-card border bg-card p-4 text-center shadow-lg">
            <strong>{t('Add a country database to fill this map.')}</strong><br />
            <span class="text-muted-foreground">
              {t('Rakitra WAF cannot ship one because of its license.')}
            </span><br />
            {#if session.can('config:write')}
              <a href="/protection/access" class="link" onclick={router.follow}>{t('Install a database')}</a>
            {:else}
              {t('An admin can install one.')}
            {/if}
          </p>
        </div>
      {:else if known.length}
        <div class="mt-2 flex items-center gap-2 text-xs/4 text-muted-foreground" aria-hidden="true">
          {t('Fewer')} <span class="scale h-1.5 w-24 rounded-full"></span> {t('More')}
        </div>
      {/if}
    </div>
    <ol
      class="grid gap-x-6 gap-y-3 sm:grid-cols-2 lg:grid-cols-4"
      aria-label={blocked ? t('Blocked requests by country') : t('Requests by country')}
    >
      {#each known.slice(0, SHOWN) as { code, count } (code)}
        <li
          class={['transition-opacity', dimmed && chosen !== code && 'opacity-50']}
          onpointerenter={() => (chosen = code)}
          onpointerleave={() => (chosen = undefined)}
        >
          <div class="flex items-baseline gap-2">
            <span class="min-w-0 flex-1 truncate" title={countryName(code)}>
              <a href={events(code)} class="link" onclick={router.follow}>{countryName(code)}</a>
            </span>
            <span class="font-semibold tabular-nums" title={formatNumber(count)}>{short(count)}</span>
            <span class="w-10 text-right text-xs/4 text-muted-foreground tabular-nums">
              {share(count, total)}
            </span>
          </div>
          <div class="mt-1 h-1.5 overflow-hidden rounded-full bg-border/60" aria-hidden="true">
            <div
              class="bar h-full rounded-full bg-(--series)"
              style:transform="translateX({(count / most) * 100 - 100}%)"
            ></div>
          </div>
        </li>
      {:else}
        <li class="text-muted-foreground">
          {data.country_database ? t('Nothing with a known country yet.') : t('No country data.')}
        </li>
      {/each}
    </ol>
  </div>
</Card>

<style>
  .scale {
    background: linear-gradient(
      to right,
      color-mix(in oklab, var(--series) 30%, var(--card)),
      var(--series)
    );
  }
  .bar {
    transition: transform 0.6s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
</style>

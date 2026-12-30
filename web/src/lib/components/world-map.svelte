<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Where requests come from. The same numbers are in the list next to it, see traffic-origins.svelte. -->
<script lang="ts">
  import { formatNumber } from '$lib/format';
  import { columns, places, rows } from '$lib/world';
  import { t } from '$lib/i18n';

  type Props = {
    /** Requests by country code. */
    counts: Map<string, number>;
    /** What is counted, for the tooltip. */
    unit: string;
    series: 1 | 2;
    nameOf: (code: string) => string;
    /** Country that is looked at. */
    chosen?: string;
    /** Requests that arrive now. */
    pings: { key: number; country: string; blocked: boolean }[];
    onpinged: (key: number) => void;
    /** Leads to more about a country. */
    onopen?: (code: string) => void;
  };
  let {
    counts,
    unit,
    series,
    nameOf,
    chosen = $bindable(),
    pings,
    onpinged,
    onopen,
  }: Props = $props();
  /** Fingers cannot point first, so their first tap only shows the number. */
  let ready = false;

  const height = rows.length;
  /** Which country each dot belongs to, row by row. */
  const grid = rows.map((row) =>
    row.split(' ').flatMap((run) => {
      const [, code = '', length = '0'] = /^([A-Z]{2})?(\d+)$/.exec(run) ?? [];
      return Array<string>(Number(length)).fill(code);
    }),
  );
  /** One path for the dots of each country. */
  const shapes = new Map<string, string>();
  grid.forEach((row, y) =>
    row.forEach((code, x) => {
      if (code) shapes.set(code, `${shapes.get(code) ?? ''}M${x + 0.5} ${y + 0.5}h0`);
    }),
  );

  const most = $derived(Math.max(1, ...counts.values()));
  /** 0 to 1. Logarithmic, because one country often has more than all others together. */
  const level = (code: string) => Math.log1p(counts.get(code) ?? 0) / Math.log1p(most);
  const fill = (code: string) =>
    counts.get(code)
      ? `color-mix(in oklab, var(--series) ${Math.round(30 + 70 * level(code))}%, var(--land))`
      : 'var(--land)';

  /** Small countries have no dot, so the marker is all there is to see. */
  const markers = $derived(
    [...counts]
      .filter(([code, count]) => count > 0 && places.has(code))
      .sort(([, a], [, b]) => b - a)
      .map(([code], index) => ({ code, busy: index < 5 }))
      .filter(({ code, busy }) => busy || !shapes.has(code)),
  );
  const left = (code: string) => `${((places.get(code)?.x ?? 0) / columns) * 100}%`;
  const top = (code: string) => `${((places.get(code)?.y ?? 0) / height) * 100}%`;

  function look(event: PointerEvent & { currentTarget: HTMLElement }) {
    const box = event.currentTarget.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * columns;
    const y = ((event.clientY - box.top) / box.height) * height;
    const near = markers.find(({ code }) => {
      const place = places.get(code);
      return place && !shapes.has(code) && Math.hypot(place.x - x, place.y - y) < 2;
    });
    let [found, distance] = [near?.code, 3];
    // The gaps between dots belong to the closest one.
    for (let row = Math.floor(y) - 1; !near && row <= y + 1; row += 1) {
      for (let column = Math.floor(x) - 1; column <= x + 1; column += 1) {
        const code = grid[row]?.[column];
        const away = Math.hypot(column + 0.5 - x, row + 0.5 - y);
        if (code && away < distance) [found, distance] = [code, away];
      }
    }
    chosen = found;
  }

  function press(event: PointerEvent & { currentTarget: HTMLElement }) {
    const before = chosen;
    look(event);
    ready = event.pointerType === 'mouse' || (before !== undefined && before === chosen);
  }
</script>

<div
  class={['map relative w-full touch-pan-y', onopen && chosen && counts.get(chosen) && 'cursor-pointer']}
  style:aspect-ratio="{columns} / {height}"
  style:--series="var(--series-{series})"
  aria-hidden="true"
  onpointermove={look}
  onpointerdown={press}
  onpointerleave={(event) => {
    // Lifting a finger is not looking away.
    if (event.pointerType !== 'touch') chosen = undefined;
  }}
  onclick={() => {
    if (ready && chosen && counts.get(chosen)) onopen?.(chosen);
  }}
>
  <svg viewBox="0 0 {columns} {height}" class="absolute inset-0 size-full">
    {#each shapes as [code, dots] (code)}
      <path
        d={dots}
        fill="none"
        stroke-width={chosen === code ? 0.95 : 0.66}
        stroke-linecap="round"
        style:stroke={chosen === code && !counts.get(code) ? 'var(--muted-foreground)' : fill(code)}
      />
    {/each}
  </svg>
  {#each markers as { code, busy } (code)}
    <span class="marker" style:left={left(code)} style:top={top(code)}>
      {#if busy}<span class="halo" style:animation-delay="{places.get(code)!.x * -37}ms"></span>{/if}
    </span>
  {/each}
  {#each pings as ping (ping.key)}
    <span
      class="ping"
      style:left={left(ping.country)}
      style:top={top(ping.country)}
      style:--ping={ping.blocked ? 'var(--danger)' : 'var(--warning)'}
      onanimationend={() => onpinged(ping.key)}
    ></span>
  {/each}
  {#if chosen && places.has(chosen)}
    <p
      class={[
        'pointer-events-none absolute z-10 -translate-y-1/2 rounded-control border bg-card px-3 py-2 whitespace-nowrap shadow-lg',
        (places.get(chosen)?.x ?? 0) > columns / 2 ? '-ml-4 -translate-x-full' : 'ml-4',
      ]}
      style:left={left(chosen)}
      style:top={top(chosen)}
    >
      <strong>{formatNumber(counts.get(chosen) ?? 0)}</strong>
      <span class="text-muted-foreground">{unit}</span><br />
      {nameOf(chosen)}
      {#if onopen && counts.get(chosen)}
        <br /><span class="text-xs/4 text-muted-foreground">{t('Select to see attacks')}</span>
      {/if}
    </p>
  {/if}
</div>

<style>
  .map {
    --land: color-mix(in oklab, var(--muted-foreground) 32%, var(--card));
  }
  path {
    transition: stroke 0.4s;
  }
  /* Only transform and opacity move, so the map is never drawn again for them. */
  .marker,
  .ping {
    position: absolute;
    border-radius: 999px;
    pointer-events: none;
  }
  .marker {
    width: 8px;
    height: 8px;
    margin: -4px;
    background: var(--series);
    box-shadow: 0 0 0 2px var(--card);
  }
  .halo {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--series);
    animation: spread 3s ease-out infinite;
  }
  .ping {
    width: 72px;
    height: 72px;
    margin: -36px;
    border: 2px solid var(--ping);
    background: color-mix(in srgb, var(--ping) 15%, transparent);
    animation: ping 1.8s ease-out both;
  }
  @media (prefers-reduced-motion: reduce) {
    .halo {
      animation: none;
    }
  }
  @keyframes spread {
    from {
      opacity: 0.6;
    }
    70%,
    to {
      opacity: 0;
      transform: scale(4.5);
    }
  }
  @keyframes ping {
    from {
      opacity: 1;
      transform: scale(0.1);
    }
    to {
      opacity: 0;
      transform: none;
    }
  }
</style>

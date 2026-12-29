<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- One line over time. Charts below each other can share the chosen point. The numbers are also in
     a table, see traffic-charts.svelte. -->
<script lang="ts">
  import { formatNumber, formatSpan } from '$lib/format';
  import { roundUp, short } from '$lib/statistics';
  import { locale, t, timeZone } from '$lib/i18n';

  type Props = {
    title: string;
    points: { time: number; value: number }[];
    /** Milliseconds between two points. */
    step: number;
    /** `1`, `2` or `3`. The same thing always has the same color. */
    series: 1 | 2 | 3;
    /** Index of the point that is looked at. */
    chosen?: number;
  };
  let { title, points, step, series, chosen = $bindable() }: Props = $props();
  const id = $props.id();

  const top = $derived(roundUp(Math.max(0, ...points.map((point) => point.value))));
  /** In percent of the width and height. */
  const x = (index: number) => (points.length < 2 ? 50 : (index / (points.length - 1)) * 100);
  const y = (value: number) => 100 - (value / top) * 100;
  const line = $derived(
    points.map((point, index) => `${index ? 'L' : 'M'}${x(index)} ${y(point.value)}`).join(''),
  );
  const ticks = $derived(
    points.length < 2
      ? []
      : [...new Set([0, 0.25, 0.5, 0.75].map((at) => Math.floor(at * (points.length - 1))))],
  );
  const point = $derived(chosen === undefined ? undefined : points[chosen]);

  const days = $derived(step * points.length > 2 * 24 * 3600 * 1000);
  const seconds = $derived(step < 60_000);
  const tick = (time: number) =>
    new Date(time).toLocaleString(locale, {
      timeZone,
      ...(days
        ? { day: 'numeric', month: 'short' }
        : { hour: '2-digit', minute: '2-digit', second: seconds ? '2-digit' : undefined }),
    });

  function look(event: PointerEvent & { currentTarget: HTMLElement }) {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    move(Math.round(((event.clientX - left) / width) * (points.length - 1)));
  }

  const move = (index: number) =>
    (chosen = points.length ? Math.min(Math.max(index, 0), points.length - 1) : undefined);

  function press(event: KeyboardEvent) {
    const last = points.length - 1;
    const now = chosen ?? last;
    const target = { ArrowLeft: now - 1, ArrowRight: now + 1, Home: 0, End: last }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    move(target);
  }
</script>

<figure style:--series="var(--series-{series})">
  <figcaption {id} class="mb-3 font-semibold">{title}</figcaption>
  <div class="grid grid-cols-[auto_1fr] gap-x-2">
    <div
      class="flex h-40 flex-col justify-between text-right text-xs/4 text-muted-foreground tabular-nums"
      aria-hidden="true"
    >
      <span class="-mt-2">{short(top)}</span>
      <span>{short(top / 2)}</span>
      <span class="-mb-2">0</span>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      role="slider"
      tabindex="0"
      aria-labelledby={id}
      aria-valuemin={0}
      aria-valuemax={Math.max(points.length - 1, 0)}
      aria-valuenow={chosen ?? Math.max(points.length - 1, 0)}
      aria-valuetext={point
        ? `${formatSpan(point.time, step)}: ${formatNumber(point.value)}`
        : t('Use the arrow keys to read each point')}
      class="relative h-40 cursor-crosshair touch-pan-y"
      onpointermove={look}
      onpointerdown={look}
      onpointerleave={() => (chosen = undefined)}
      onblur={() => (chosen = undefined)}
      onkeydown={press}
    >
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        class="absolute inset-0 size-full overflow-visible"
        aria-hidden="true"
      >
        {#each [0, 50, 100] as height (height)}
          <path d="M0 {height}H100" class="stroke-border" vector-effect="non-scaling-stroke" />
        {/each}
        {#if points.length > 1}
          <path d="{line}L100 100L0 100Z" fill="var(--series)" fill-opacity="0.1" />
          <path
            d={line}
            fill="none"
            stroke="var(--series)"
            stroke-width="2"
            stroke-linejoin="round"
            stroke-linecap="round"
            vector-effect="non-scaling-stroke"
          />
        {/if}
        {#if point && chosen !== undefined}
          <path
            d="M{x(chosen)} 0V100"
            class="stroke-muted-foreground"
            vector-effect="non-scaling-stroke"
          />
        {/if}
      </svg>
      {#if point && chosen !== undefined}
        <span
          class="absolute size-3 -translate-1/2 rounded-full border-2 border-card bg-(--series)"
          style:left="{x(chosen)}%"
          style:top="{y(point.value)}%"
        ></span>
        <p
          class="pointer-events-none absolute -top-2 z-10 rounded-control border bg-card px-3 py-2 whitespace-nowrap shadow-sm"
          style:left={x(chosen) < 50 ? `calc(${x(chosen)}% + 12px)` : undefined}
          style:right={x(chosen) < 50 ? undefined : `calc(${100 - x(chosen)}% + 12px)`}
        >
          <strong>{formatNumber(point.value)}</strong><br />
          <span class="text-xs/4 text-muted-foreground">{formatSpan(point.time, step)}</span>
        </p>
      {/if}
    </div>
    <div></div>
    <div class="relative mt-2 h-4 text-xs/4 text-muted-foreground tabular-nums" aria-hidden="true">
      {#each ticks as index (index)}
        <span class="absolute whitespace-nowrap" style:left="{x(index)}%">
          {tick(points[index]?.time ?? 0)}
        </span>
      {/each}
    </div>
  </div>
</figure>

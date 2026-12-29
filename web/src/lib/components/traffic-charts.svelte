<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Requests and blocked requests differ too much for one axis, so each has its own chart. -->
<script lang="ts">
  import LineChart from '$lib/components/line-chart.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import { formatNumber, formatSpan } from '$lib/format';
  import { finished, type Statistics } from '$lib/statistics';

  let { data, errors = false }: { data: Statistics; errors?: boolean } = $props();
  let chosen = $state<number>();

  const points = $derived(finished(data.series, data.step, data.until));
  const of = (count: (point: Statistics['series'][number]) => number) =>
    points.map((point) => ({ time: point.time, value: count(point) }));
</script>

<Card class="min-w-0">
  <h2 class="mb-4 text-section-title font-semibold">Traffic</h2>
  <div class="grid gap-6 {errors ? 'lg:grid-cols-3' : 'lg:grid-cols-2'}">
    <LineChart title="Request" points={of((p) => p.requests)} step={data.step} series={1} bind:chosen />
    <LineChart title="Blocked" points={of((p) => p.blocked)} step={data.step} series={2} bind:chosen />
    {#if errors}
      <LineChart
        title="Error 4xx and 5xx"
        points={of((p) => p.client_errors + p.server_errors)}
        step={data.step}
        series={3}
        bind:chosen
      />
    {/if}
  </div>
  <details class="mt-4">
    <summary class="link cursor-pointer">View as a table</summary>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="mt-3 max-h-80 overflow-auto" role="region" aria-label="Traffic table" tabindex="0">
      <table class="w-full text-left tabular-nums [&_:is(td,th)]:px-3 [&_:is(td,th)]:py-1.5">
        <thead class="text-muted-foreground">
          <tr>
            <th>Time</th><th>Request</th><th>Blocked</th><th>Flagged</th><th>4xx</th><th>5xx</th>
          </tr>
        </thead>
        <tbody>
          {#each data.series as point (point.time)}
            <tr class="border-t">
              <td class="whitespace-nowrap">{formatSpan(point.time, data.step)}</td>
              <td>{formatNumber(point.requests)}</td>
              <td>{formatNumber(point.blocked)}</td>
              <td>{formatNumber(point.flagged)}</td>
              <td>{formatNumber(point.client_errors)}</td>
              <td>{formatNumber(point.server_errors)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </details>
</Card>

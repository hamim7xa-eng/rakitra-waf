<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { session } from '$lib/session.svelte';

  let { result }: { result: Schemas['Replay'] } = $props();
  const totals = $derived([
    ['Newly blocked', result.newly_blocked],
    ['Now let through', result.newly_allowed],
    ['Newly flagged', result.newly_flagged],
    ['No longer flagged', result.cleared],
    ['Unchanged', result.same],
  ] as const);
  let tab = $state<'blocked' | 'allowed'>('blocked');
  const samples = $derived(result.samples.filter((sample) => sample.change === tab));
  let open = $state('');
</script>

<Card class="space-y-4">
  <h2 class="text-section-title font-semibold">Result</h2>
  {#if result.available === 0}
    <p>No requests were recorded in this period, so the effect cannot be known.</p>
  {:else}
    <dl role="status" class="grid grid-cols-2 gap-4 sm:grid-cols-5">
      {#each totals as [label, value] (label)}
        <div>
          <dt class="text-muted-foreground">{label}</dt>
          <dd class="text-section-title font-semibold">{formatNumber(value)}</dd>
        </div>
      {/each}
    </dl>
    {#if result.allowed_attacks}
      <Notice kind="danger">
        {formatNumber(result.allowed_attacks)} requests that would now get through were marked as attacks.
      </Notice>
    {/if}
    <ul class="list-disc space-y-1 pl-5 text-muted-foreground">
      <li>
        Checked {formatNumber(result.examined)} of {formatNumber(result.available)} recorded requests{result.complete
          ? '.'
          : ', starting with the newest. This result is partial.'}
      </li>
      <li>
        Flagged and blocked requests are always recorded. Of normal requests, {result.sample_percent}% are recorded.
      </li>
      {#if result.without_body}
        <li>
          {formatNumber(result.without_body)} recordings have no body, so attacks inside it cannot be
          seen.
        </li>
      {/if}
      {#if result.errors}
        <li>{formatNumber(result.errors)} recordings could not be checked.</li>
      {/if}
    </ul>
    {#if result.newly_blocked + result.newly_allowed > 0}
      <div role="group" aria-label="Sample requests" class="flex flex-wrap gap-2">
        {#each [['blocked', 'Newly blocked'], ['allowed', 'Now let through']] as const as [value, label] (value)}
          <Button
            variant={tab === value ? 'primary' : 'outline'}
            aria-pressed={tab === value}
            onclick={() => (tab = value)}>{label}</Button
          >
        {/each}
      </div>
      {#if samples.length === 0}
        <p class="text-muted-foreground">None.</p>
      {:else}
        <table class="table">
          <thead>
            <tr><th>Time</th><th>Application</th><th>Request</th><th>Rule</th></tr>
          </thead>
          <tbody>
            {#each samples as sample, index (index)}
              <tr>
                <td>
                  {#if sample.event && session.can('events:read')}
                    <button type="button" class="link" onclick={() => (open = sample.event ?? '')}>
                      {formatTime(sample.time)}
                    </button>
                  {:else}{formatTime(sample.time)}{/if}
                </td>
                <td data-label="Application">{sample.app}</td>
                <td data-label="Request">
                  <span class="font-mono text-xs/4">{sample.method} {sample.path}</span>
                </td>
                <td data-label="Rule">
                  {#each sample.rules as hit, place (place)}
                    <span class="block font-mono text-xs/4">{hit.rule} {hit.location}</span>
                  {/each}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="text-muted-foreground">Only the 20 most recent samples are shown.</p>
      {/if}
    {/if}
    {#if result.rules.length}
      <h3 class="font-semibold">Matching requests per rule</h3>
      <table class="table">
        <thead><tr><th>Rule</th><th>Now</th><th>After the change</th></tr></thead>
        <tbody>
          {#each result.rules as rule (rule.rule)}
            <tr>
              <td class="font-mono text-xs/4">{rule.rule}</td>
              <td data-label="Now">{formatNumber(rule.before)}</td>
              <td data-label="After the change">{formatNumber(rule.after)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/if}
</Card>
{#if open}<EventDetail id={open} onclose={() => (open = '')} />{/if}

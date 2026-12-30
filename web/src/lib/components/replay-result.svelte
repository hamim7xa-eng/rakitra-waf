<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What a change would have done to recorded requests. -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { placeText } from '$lib/events';
  import { formatAway, formatExact, formatNumber } from '$lib/format';
  import { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';

  let { result }: { result: Schemas['Replay'] } = $props();
  const titles = new RuleTitles();

  const totals = $derived([
    [t('Would be blocked'), t('got through before'), result.newly_blocked, 'text-danger'],
    [t('Would get through'), t('blocked before'), result.newly_allowed, 'text-warning'],
    [t('No difference'), t('handled as before'), result.same, ''],
  ] as const);
  let tab = $state('');
  const shown = $derived(tab || (result.newly_blocked ? 'blocked' : 'allowed'));
  const samples = $derived(result.samples.filter((sample) => sample.change === shown));
  /** Enough to judge. The rest is there for those who doubt. */
  const FEW = 5;
  let all = $state(false);
  let open = $state('');
</script>

<Card class="space-y-5">
  {#if result.available === 0}
    <h2 class="text-section-title font-semibold">{t('Nothing to try it on')}</h2>
    <p>{t('No requests were recorded in this period. Choose a longer one.')}</p>
  {:else}
    <div>
      <h2 class="text-section-title font-semibold">
        {#if result.newly_blocked}
          {n(result.newly_blocked, '1 more request would be blocked', '{count} more requests would be blocked')}
        {:else if result.newly_allowed}
          {n(result.newly_allowed, '1 more request would get through', '{count} more requests would get through')}
        {:else}{t('Nobody else would be blocked')}{/if}
      </h2>
      <p class="text-muted-foreground">
        {#if result.newly_blocked}
          {t('Look at the examples below. If they are real visitors, blocking them would be a mistake.')}
        {:else}
          {n(result.examined, 'Out of 1 request that was recorded.', 'Out of {count} requests that were recorded.')}
        {/if}
      </p>
    </div>
    <dl role="status" class="grid gap-3 sm:grid-cols-3">
      {#each totals as [label, about, value, color] (label)}
        <div class="flex flex-col-reverse justify-end rounded-control border bg-background/60 p-4">
          <dt>{label}<span class="block text-xs/4 text-muted-foreground">{about}</span></dt>
          <dd class={['text-2xl/8 font-semibold tabular-nums', value > 0 && color]}>
            {formatNumber(value)}
          </dd>
        </div>
      {/each}
    </dl>
    {#if result.allowed_attacks}
      <Notice kind="danger">
        {t('{allowed_attacks} of those that would get through were marked as attacks.', { allowed_attacks: formatNumber(result.allowed_attacks) })}
      </Notice>
    {/if}
    {#if result.newly_blocked + result.newly_allowed > 0}
      <div>
        <div class="mb-3 flex flex-wrap items-center gap-3">
          <h3 class="mr-auto font-semibold">{t('Newest examples')}</h3>
          {#if result.newly_blocked && result.newly_allowed}
            <Choice
              label={t('Examples')}
              options={[
                { value: 'blocked', label: t('Would be blocked') },
                { value: 'allowed', label: t('Would get through') },
              ]}
              bind:value={() => shown, (value) => (tab = value)}
            />
          {/if}
        </div>
        <ul class="rounded-control border">
          {#each all ? samples : samples.slice(0, FEW) as sample, index (index)}
            <li class="flex flex-wrap items-baseline gap-x-6 gap-y-1 border-t px-4 py-3 first:border-t-0">
              <div class="min-w-0 flex-1 basis-64">
                <p class="font-mono text-xs/5 wrap-anywhere">{sample.method} {sample.path}</p>
                <p class="wrap-anywhere text-muted-foreground">
                  {sample.app}{#each sample.rules as hit, place (place)}{place ? '; ' : ': '}{titles.of(
                      hit.rule,
                    )}{hit.location ? t(' in {place}', { place: placeText(hit.location) }) : ''}{/each}
                </p>
              </div>
              <span class="text-muted-foreground" title={formatExact(sample.time)}>
                {formatAway(sample.time)}
              </span>
              {#if sample.event && session.can('events:read')}
                <button type="button" class="link" onclick={() => (open = sample.event ?? '')}>
                  {t('See the request')}
                </button>
              {/if}
            </li>
          {:else}
            <li class="px-4 py-3 text-muted-foreground">{t('No examples were kept.')}</li>
          {/each}
        </ul>
        {#if samples.length > FEW && !all}
          <Button variant="ghost" class="mt-2" onclick={() => (all = true)}>
            {t('Show all {count} examples', { count: samples.length })}
          </Button>
        {/if}
      </div>
    {/if}
    <details>
      <summary class="cursor-pointer font-semibold">{t('How sure is this?')}</summary>
      <ul class="mt-2 list-disc space-y-1 pl-5 text-muted-foreground">
        <li>
          {result.complete
            ? t('Tried on {tried} of {all} recorded requests.', { tried: formatNumber(result.examined), all: formatNumber(result.available) })
            : t('Tried on {tried} of {all} recorded requests, the newest first. The rest was too much for one try.', { tried: formatNumber(result.examined), all: formatNumber(result.available) })}
        </li>
        <li>
          {t('Every request that matched a rule is recorded, but only {sample_percent}% of the others. The real numbers can be higher.', { sample_percent: result.sample_percent })}
        </li>
        {#if result.without_body}
          <li>
            {t('{without_body} recordings have no body, so what was in it is unknown.', { without_body: formatNumber(result.without_body) })}
          </li>
        {/if}
        {#if result.newly_flagged || result.cleared}
          <li>
            {t('{newly_flagged} would newly match a rule without being blocked, and {cleared} would no longer match any.', { newly_flagged: formatNumber(result.newly_flagged), cleared: formatNumber(result.cleared) })}
          </li>
        {/if}
        {#if result.errors}
          <li>{t('{errors} recordings could not be tried.', { errors: formatNumber(result.errors) })}</li>
        {/if}
      </ul>
      {#if result.rules.length}
        <table class="table mt-3">
          <thead><tr><th>{t('Rule')}</th><th>{t('Matches now')}</th><th>{t('Matches after the change')}</th></tr></thead>
          <tbody>
            {#each result.rules as rule (rule.rule)}
              <tr>
                <td>{titles.of(rule.rule)} <span class="font-mono text-xs/4">{rule.rule}</span></td>
                <td data-label={t('Matches now')}>{formatNumber(rule.before)}</td>
                <td data-label={t('Matches after the change')}>{formatNumber(rule.after)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </details>
  {/if}
</Card>
{#if open}<EventDetail id={open} onclose={() => (open = '')} />{/if}

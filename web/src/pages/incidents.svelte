<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W14b -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatExact } from '$lib/format';
  import { counted, incidentPath, stageName } from '$lib/incidents';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { countryName } from '$lib/statistics';
  import { t } from '$lib/i18n';

  let level = $state('');
  let hours = $state('168');
  let app = $state('');

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const incidents = new Resource(() =>
    ask(
      api.POST('/api/v1/incidents/search', {
        body: {
          app: app || null,
          client: null,
          level: level || null,
          since_hours: Number(hours),
          limit: 200,
        },
      }),
    ),
  );
</script>

<Title
  text={t('Incidents')}
  about={t('Suspicious requests of one visitor, put together so that you see how far an attack went.')}
/>
<div class="mb-4 flex flex-wrap items-center gap-3">
  <Choice
    label={t('Severity')}
    options={[
      { value: '', label: t('All') },
      { value: 'medium', label: t('Medium and up') },
      { value: 'high', label: t('High and up') },
    ]}
    bind:value={level}
    onchange={incidents.refresh}
  />
  <Choice
    label={t('Time')}
    options={[
      { value: '24', label: t('24 hours') },
      { value: '168', label: t('7 days') },
      { value: '720', label: t('30 days') },
    ]}
    bind:value={hours}
    onchange={incidents.refresh}
  />
  <select
    class="field w-auto max-w-full"
    aria-label={t('Application')}
    bind:value={app}
    onchange={incidents.refresh}
  >
    <option value="">{t('All applications')}</option>
    {#each apps.data ?? [] as item (item.name)}<option>{item.name}</option>{/each}
  </select>
</div>
<Load resource={incidents}>
  {#snippet children(list)}
    {#if list.length === 0}
      <Card class="py-12 text-center">
        <h2 class="text-section-title font-semibold">{t('No incidents')}</h2>
        <p class="mt-1 text-muted-foreground">
          {level || app ? t('Nothing fits these filters.') : t('No visitor did something suspicious in this time.')}
        </p>
      </Card>
    {:else}
      <ul class="divide-y overflow-hidden rounded-card border bg-card" aria-label={t('Incidents')}>
        {#each list as incident (incident.id)}
          <li
            class="relative grid items-center gap-x-4 gap-y-1 px-4 py-3 transition-colors hover:bg-background md:grid-cols-[6.5rem_minmax(0,1fr)_11rem_8rem]"
          >
            <span><Badge name={badge(incident.level)} /></span>
            <div class="min-w-0">
              <!-- The whole row can be selected. -->
              <a
                href={incidentPath(incident.id)}
                class="font-semibold after:absolute after:inset-0"
                onclick={router.follow}
              >
                {incident.stages.map(({ stage }) => stageName(stage)).join(' → ')}
                <span class="sr-only">, {incident.id}</span>
              </a>
              <p class="truncate text-muted-foreground" title={incident.apps.join(', ')}>
                <span class={incident.not_blocked ? 'text-danger' : ''}>{counted(incident)}</span>
                · {incident.apps.join(', ')}
              </p>
            </div>
            <p class="min-w-0">
              <span class="block truncate">
                {incident.country ? countryName(incident.country) : t('Unknown country')}
              </span>
              <span class="block truncate font-mono text-xs/4 text-muted-foreground" title={incident.client}>
                {incident.client}
              </span>
            </p>
            <time
              class="text-muted-foreground md:text-right"
              datetime={new Date(incident.last).toISOString()}
              title={formatExact(incident.last)}>{formatAway(incident.last)}</time
            >
          </li>
        {/each}
      </ul>
      {#if list.length === 200}
        <p class="mt-3 text-muted-foreground">{t('Only the 200 most serious are shown.')}</p>
      {/if}
    {/if}
  {/snippet}
</Load>

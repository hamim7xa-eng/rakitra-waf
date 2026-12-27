<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W37 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import ExportLink from '$lib/components/export-link.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  const areas = {
    '': 'All actions',
    login: 'Login',
    'user.': 'Users',
    'token.': 'Token',
    'app.': 'Applications',
    'rule.': 'Rules',
    'access.': 'IPs and regions',
    'geoip.': 'GeoIP database',
    'config.': 'Configuration',
    'exception.': 'Exceptions',
    'event.': 'Event',
    'audit.': 'Audit log exports',
    'data.': 'Data and privacy',
    denied: 'Not permitted',
  };
  let actor = $state('');
  let action = $state('');
  let limit = $state(50);
  const entries = new Resource(() =>
    ask(
      api.POST('/api/v1/audit/search', {
        body: {
          actor: actor.trim() || null,
          action: action || null,
          since_hours: null,
          before: null,
          limit,
        },
      }),
    ),
  );

  function search(event?: SubmitEvent) {
    event?.preventDefault();
    limit = 50;
    void entries.refresh();
  }
</script>

<Title text="Audit log" about="Who changed what. Entries cannot be edited from the panel, CLI, or API.">
  <ExportLink path="/api/v1/audit/export" query={{ actor: actor.trim(), action }} />
</Title>
<form onsubmit={search} class="mb-4 flex flex-wrap items-end gap-3">
  <Field label="Action">
    {#snippet control(id)}
      <select {id} class="field" bind:value={action} onchange={() => search()}>
        {#each Object.entries(areas) as [value, label] (value)}<option {value}>{label}</option>{/each}
      </select>
    {/snippet}
  </Field>
  <Field label="Actor" placeholder="ana@example.com" bind:value={actor} />
  <Button type="submit" variant="outline">Search</Button>
</form>
<Load resource={entries} empty="No matching entries.">
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Time</th><th>Actor</th><th>Action</th><th>Object</th><th>Result</th></tr>
      </thead>
      <tbody>
        {#each list as entry (entry.number)}
          <tr>
            <td class="whitespace-nowrap">{formatExact(entry.time)}</td>
            <td data-label="Actor">
              {entry.actor}<br />
              <span class="text-muted-foreground">{entry.interface.toUpperCase()}, {entry.address}</span>
            </td>
            <td data-label="Action" class="font-mono text-xs/5">{entry.action}</td>
            <td data-label="Object">{entry.object}</td>
            <td data-label="Result">
              <Badge name={entry.result === 'ok' ? 'succeeded' : badge(entry.result)} />
              {#if entry.detail}<br />{entry.detail}{/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if list.length >= limit && limit < 1000}
      <Button
        variant="outline"
        class="mt-4"
        onclick={() => {
          limit = Math.min(limit * 2, 1000);
          void entries.refresh();
        }}>Show more</Button
      >
    {/if}
  {/snippet}
</Load>

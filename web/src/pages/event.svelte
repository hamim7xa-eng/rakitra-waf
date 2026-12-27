<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W14 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import EventDetail from '$lib/components/event-detail.svelte';
  import ExportLink from '$lib/components/export-link.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { categoryNames } from '$lib/statistics';

  /** From links in the statistics, see `eventsPath`. */
  const asked = new URLSearchParams(location.hash.slice(1));
  const periods = [
    { hours: 1, label: '1 hour' },
    { hours: 24, label: '24 hours' },
    { hours: 168, label: '7 days' },
    { hours: 720, label: '30 days' },
  ];
  const wanted = Number(asked.get('hours') ?? 24);

  let action = $state('');
  let category = $state(asked.get('category') ?? '');
  let app = $state(asked.get('app') ?? '');
  let text = $state(asked.get('client') ?? asked.get('rule') ?? '');
  let hours = $state((periods.find((period) => period.hours >= wanted) ?? { hours: 720 }).hours);
  let limit = $state(50);
  let live = $state(false);
  let open = $state('');

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const events = new Resource(() =>
    ask(
      api.POST('/api/v1/events/search', {
        body: {
          action: action || null,
          app: app || null,
          category: category || null,
          // An IP address, or otherwise the id of a rule.
          client: /[.:]/.test(text) ? text.trim() : null,
          rule: text.trim() && !/[.:]/.test(text) ? text.trim() : null,
          since_hours: hours,
          after: null,
          limit,
        },
      }),
    ),
  );

  $effect(() => {
    if (!live) return;
    // Rows must not move while someone reads further down.
    const timer = setInterval(() => scrollY < 200 && !open && events.refresh(), 3000);
    return () => clearInterval(timer);
  });

  function search(event?: SubmitEvent) {
    event?.preventDefault();
    if (/^rkt-/i.test(text.trim())) {
      open = text.trim();
      text = '';
      return;
    }
    limit = 50;
    void events.refresh();
  }
</script>

<Title text="Events" about="Blocked or flagged requests.">
  <label class="flex min-h-10 items-center gap-2">
    <input type="checkbox" bind:checked={live} /> Live
  </label>
  <ExportLink
    path="/api/v1/events/export"
    query={{
      action,
      app,
      category,
      client: /[.:]/.test(text) ? text.trim() : null,
      rule: /[.:]/.test(text) ? null : text.trim(),
      since_hours: hours,
    }}
  />
</Title>
<form onsubmit={search} class="mb-4 flex flex-wrap items-end gap-3">
  <Field label="Search" placeholder="Block ID, IP, or rule" bind:value={text} />
  <Field label="Time">
    {#snippet control(id)}
      <select {id} class="field" bind:value={hours} onchange={() => search()}>
        {#each periods as period (period.hours)}
          <option value={period.hours}>{period.label}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Field label="Action">
    {#snippet control(id)}
      <select {id} class="field" bind:value={action} onchange={() => search()}>
        <option value="">All</option>
        <option value="blocked">Blocked</option>
        <option value="flagged">Flagged</option>
      </select>
    {/snippet}
  </Field>
  <Field label="Category">
    {#snippet control(id)}
      <select {id} class="field" bind:value={category} onchange={() => search()}>
        <option value="">All</option>
        {#each Object.entries(categoryNames) as [name, label] (name)}
          <option value={name}>{label}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Field label="Application">
    {#snippet control(id)}
      <select {id} class="field" bind:value={app} onchange={() => search()}>
        <option value="">All</option>
        <!-- The list is loaded later than a chosen application is shown. -->
        {#if app && !apps.data}<option>{app}</option>{/if}
        {#each apps.data ?? [] as item (item.name)}<option>{item.name}</option>{/each}
      </select>
    {/snippet}
  </Field>
  <Button type="submit" variant="outline">Search</Button>
</form>
<Load resource={events} empty="No matching events.">
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Time</th><th>Action</th><th>Application</th><th>Request</th><th>Rule</th><th>IP</th></tr>
      </thead>
      <tbody>
        {#each list as event (event.number)}
          <tr>
            <td>
              <button type="button" class="link text-left" onclick={() => (open = event.id)}>
                {formatExact(event.time)}
                <span class="sr-only">Open {event.id}</span>
              </button>
            </td>
            <td data-label="Action"><Badge name={badge(event.action)} /></td>
            <td data-label="Application">{event.app}</td>
            <td data-label="Request" class="font-mono text-xs/5">{event.method} {event.path}</td>
            <td data-label="Rule" class="font-mono text-xs/5">
              {[...new Set(event.rules.map((hit) => hit.rule))].join(', ') || event.error}
            </td>
            <td data-label="IP" class="font-mono text-xs/5">{event.client ?? '-'}</td>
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
          void events.refresh();
        }}>Show more</Button
      >
    {/if}
  {/snippet}
</Load>
{#if open}
  <EventDetail id={open} onclose={() => (open = '')} />
{/if}

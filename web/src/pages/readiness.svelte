<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- EZ-09. It only advises. -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  const rules = new Resource(() => ask(api.GET('/api/v1/readiness')));
</script>

<Title
  text="Blocking readiness"
  about="Rules that only record so far, and whether there is enough data to start blocking. You decide."
/>
<Load resource={rules} empty="No rules are in record-only mode. All of them block or are turned off.">
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Application</th><th>Rule</th><th>Advice</th><th>Request</th><th>Events</th></tr>
      </thead>
      <tbody>
        {#each list as item (item.app + ' ' + item.rule)}
          <tr>
            <td>{item.app}</td>
            <td data-label="Rule">
              {item.name}<br /><span class="font-mono text-xs/4">{item.rule}</span>
            </td>
            <td data-label="Saran"><Badge name={badge(item.state)} /><br />{item.why}</td>
            <td data-label="Request">{formatNumber(item.requests)} in {item.days} days</td>
            <td data-label="Events">{formatNumber(item.events)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/snippet}
</Load>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W04 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { certificateText, healthy, newApp, rate } from '$lib/apps';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  $effect(() => {
    const timer = setInterval(apps.refresh, 10_000);
    return () => clearInterval(timer);
  });
</script>

<Title text="Applications" about="The sites and APIs you protect.">
  {#if session.can('config:write')}
    <Button onclick={() => router.go(newApp)}>+ Add application</Button>
  {/if}
</Title>
<Load resource={apps} empty="No applications yet.">
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Name</th><th>Domain</th><th>Status</th><th>Healthy upstreams</th><th>RPS</th><th>Blocked 24 h</th><th>Certificate</th></tr>
      </thead>
      <tbody>
        {#each list as app (app.name)}
          <tr>
            <td><a href="/apps/{app.name}" class="link font-semibold" onclick={router.follow}>{app.name}</a></td>
            <td data-label="Domain">{app.domains.join(', ')}</td>
            <td data-label="Status">
              <Badge name={healthy(app) === 0 ? 'offline' : badge(app.mode)} />
              {#if app.paused_until}<br />until {formatTime(app.paused_until)}{/if}
            </td>
            <td data-label="Healthy upstreams">
              {healthy(app)}/{app.upstreams.length}
              {#each app.upstreams.filter((item) => !item.healthy) as item (item.address)}
                <br /><span class="font-mono text-xs/4 text-danger">✕ {item.address}</span>
              {/each}
            </td>
            <td data-label="RPS">{formatNumber(rate(app.requests_per_second))}</td>
            <td data-label="Blocked 24 h">{formatNumber(app.blocked)}</td>
            <td data-label="Certificate">
              {certificateText(app)}
              {#if app.certificate?.error}
                <br /><span class="text-danger">{app.certificate.error}</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/snippet}
</Load>

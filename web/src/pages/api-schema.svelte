<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import { Resource } from '$lib/resource.svelte';

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
</script>

<Card>
  <h2 class="text-section-title font-semibold">Schemas and protocols</h2>
  <p class="mb-3 text-muted-foreground">Configured per application.</p>
  <Load resource={apps}>
    <ul>
      {#each apps.data ?? [] as app (app.name)}
        <li><a href="/apps/{encodeURIComponent(app.name)}/api">{app.name}</a></li>
      {/each}
    </ul>
  </Load>
</Card>

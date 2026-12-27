<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W31 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import MetricsForm from '$lib/components/metrics-form.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';

  const integrations = new Resource(() => ask(api.GET('/api/v1/integrations')));
</script>

<Title
  text="Metrics"
  about="Numbers for Prometheus: requests, blocks, latency, upstreams, and certificates."
/>
<Load resource={integrations}>
  {#snippet children({ metrics })}
    <MetricsForm {metrics} refresh={integrations.refresh} />
  {/snippet}
</Load>

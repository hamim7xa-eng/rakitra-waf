<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W35 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import DataForm from '$lib/components/data-form.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';

  const data = new Resource(() => ask(api.GET('/api/v1/data')));
</script>

<Title text="Data and privacy" about="How long data is kept, what is recorded, and what is masked." />
<Load resource={data}>
  {#snippet children(overview)}
    <DataForm {overview} refresh={data.refresh} />
  {/snippet}
</Load>

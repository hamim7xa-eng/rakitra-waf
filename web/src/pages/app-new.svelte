<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W05 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import AppWizard from '$lib/components/app-wizard.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';

  const options = new Resource(() => ask(api.GET('/api/v1/app-options')));
</script>

<a href="/apps" class="link mb-2 inline-block" onclick={router.follow}>All applications</a>
<Title
  text="Add application"
  about="Four short questions. Nothing changes on your server until you confirm at the end."
/>
<Load resource={options}>
  {#snippet children(data)}<AppWizard options={data} />{/snippet}
</Load>

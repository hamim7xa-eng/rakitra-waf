<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { advisor } from '$lib/advisor.svelte';
  import { api, ask } from '$lib/api/client';
  import AdvisorForm from '$lib/components/advisor-form.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';

  const state = new Resource(() => ask(api.GET('/api/v1/advisor')));
  const refresh = async () => {
    await Promise.all([state.refresh(), advisor.load()]);
  };
</script>

<Title
  text={t('AI Advisor')}
  about={t('A language model helps to decide whether a blocked request was an attack or a real visitor. It only gives advice, and it cannot change anything.')}
/>
<Load resource={state}>
  {#snippet children(found)}<AdvisorForm {found} {refresh} />{/snippet}
</Load>

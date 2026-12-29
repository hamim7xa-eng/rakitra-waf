<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W26 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import ApiCard from '$lib/components/api-card.svelte';
  import Steps from '$lib/components/steps.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';

  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
</script>

<Title
  text={t('API protection')}
  about={t('The rules stop what looks dangerous. This also stops what is unknown: you approve a list of what your API is used for, and everything else can be blocked.')}
/>
<div class="mb-8">
  <Verdict
    look="neutral"
    title={t('Do you need this?')}
    text={t('An API is the part of an application that programs talk to, for example your mobile app. Use this for an application that is only an API, such as api.example.com. For a website with normal pages you can skip it: every page that is missing from the list would be blocked too.')}
  />
</div>
<Steps
  steps={[
    [t('Learn'), t('Rakitra WAF watches which addresses and fields are used. It remembers names, not values.')],
    [t('Check the list'), t('You look at what it found, and leave out what does not belong.')],
    [t('Guard'), t('At first, everything else is only recorded. When no real visitor is among it, start to block.')],
  ]}
/>
<h2 class="mb-3 text-section-title font-semibold">{t('Your applications')}</h2>
<Load resource={apps} empty={t('Add an application first. Then you can protect its API here.')}>
  {#snippet children(list)}
    <ul class="space-y-4">
      {#each list as app (app.name)}<li><ApiCard {app} /></li>{/each}
    </ul>
  {/snippet}
</Load>

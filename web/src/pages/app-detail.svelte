<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W05 to W09 -->
<script lang="ts">
  import { newApp } from '$lib/apps';
  import AppView from '$lib/components/app-view.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import New from './app-new.svelte';
  import { t } from '$lib/i18n';

  const [name, tab] = $derived(router.path.split('/').slice(2).map(decodeURIComponent));
</script>

{#if router.path !== newApp}
  {#key name}<AppView name={name ?? ''} tab={tab ?? ''} />{/key}
{:else if session.can('config:write')}
  <New />
{:else}
  <p>{t('Adding an application requires the Admin role.')}</p>
{/if}

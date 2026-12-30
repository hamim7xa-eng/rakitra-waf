<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The language of the panel. The page is loaded again, because texts are made while it loads. -->
<script lang="ts">
  import Languages from '@lucide/svelte/icons/languages';
  import { language, languages, t } from '$lib/i18n';
  import { stored } from '$lib/stored';

  function choose(event: Event & { currentTarget: HTMLSelectElement }) {
    if (stored.set('language', event.currentTarget.value)) location.reload();
    else event.currentTarget.value = language;
  }
</script>

<label class="flex items-center gap-2">
  <Languages class="size-4 shrink-0" aria-hidden="true" />
  <span class="sr-only">{t('Language')}</span>
  <select class="field w-auto" value={language} onchange={choose}>
    {#each languages as { code, name } (code)}<option value={code} lang={code}>{name}</option>{/each}
  </select>
</label>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Which applications a person may use: all, or only some. -->
<script lang="ts">
  import Choice from '$lib/components/ui/choice.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    /** All applications that exist. */
    names: string[];
    reach: string;
    /** Only counts when `reach` is `some`. */
    chosen: string[];
  };
  let { names, reach = $bindable(), chosen = $bindable() }: Props = $props();
  /** An application that was removed can still be taken off the list. */
  const listed = $derived([...new Set([...names, ...chosen])]);
</script>

<div class="space-y-3">
  <p class="font-semibold" aria-hidden="true">{t('For which applications?')}</p>
  <div class="w-fit">
    <Choice
      label={t('For which applications?')}
      options={[
        { value: 'all', label: t('All of them') },
        { value: 'some', label: t('Only some') },
      ]}
      bind:value={reach}
    />
  </div>
  {#if reach === 'some'}
    <div class="flex flex-wrap gap-x-5 gap-y-2">
      {#each listed as name (name)}
        <label class="flex items-center gap-2 wrap-anywhere">
          <input type="checkbox" value={name} bind:group={chosen} />
          {name}
          {#if !names.includes(name)}<span class="text-muted-foreground">{t('(removed)')}</span>{/if}
        </label>
      {/each}
    </div>
    <p class="text-muted-foreground">
      {chosen.length
        ? t('They do not see the others, or anything about the whole server.')
        : t('Choose at least one application.')}
    </p>
  {:else}
    <p class="text-muted-foreground">{t('Also applications that you add later.')}</p>
  {/if}
</div>

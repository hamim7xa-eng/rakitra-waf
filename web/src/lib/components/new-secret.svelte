<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A new password or passphrase, typed twice, with the rules that tick off while typing. -->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import CheckBox from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    /** For example "password". */
    kind: string;
    hint?: string;
    required?: boolean;
    value: string;
    /** Whether it can be sent. The server checks it again. */
    ok?: boolean;
  };
  let {
    kind,
    hint,
    required = true,
    value = $bindable(),
    ok = $bindable(false),
  }: Props = $props();
  let repeated = $state('');
  let shown = $state(false);
  const type = $derived(shown ? 'text' : 'password');
  const rules = $derived([
    { text: t('12 characters or more'), met: [...value].length >= 12 },
    { text: kind === 'password' ? t('Both passwords match') : t('Both passphrases match'), met: value !== '' && value === repeated },
  ]);

  $effect(() => {
    ok = rules.every(({ met }) => met) || (!required && !value && !repeated);
  });
  // Cleared by the page after it was saved.
  $effect(() => {
    if (!value) repeated = '';
  });
</script>

<div class="max-w-md space-y-4">
  <Field label={kind === 'password' ? t('New password') : t('New passphrase')} {hint}>
    {#snippet control(id)}
      <input
        {id}
        {type}
        class="field"
        autocomplete="new-password"
        autocapitalize="off"
        spellcheck="false"
        {required}
        aria-describedby={hint && `${id}-hint`}
        {value}
        oninput={(event) => (value = event.currentTarget.value)}
      />
    {/snippet}
  </Field>
  <Field label={kind === 'password' ? t('Repeat new password') : t('Repeat new passphrase')}>
    {#snippet control(id)}
      <input
        {id}
        {type}
        class="field"
        autocomplete="new-password"
        autocapitalize="off"
        spellcheck="false"
        {required}
        value={repeated}
        oninput={(event) => (repeated = event.currentTarget.value)}
      />
    {/snippet}
  </Field>
  <CheckBox label={kind === 'password' ? t('Show the password') : t('Show the passphrase')} bind:checked={shown} />
  <ul class="space-y-1.5">
    {#each rules as { text, met } (text)}
      <li class={['flex items-center gap-2', met ? 'text-success' : 'text-muted-foreground']}>
        <span class={['grid size-4 place-items-center rounded-full border', met && 'border-success']}>
          {#if met}<Check class="size-3" aria-hidden="true" />{/if}
        </span>
        {text}
        {#if met}<span class="sr-only">{t('(done)')}</span>{/if}
      </li>
    {/each}
  </ul>
</div>

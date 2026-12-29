<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Option from '$lib/components/ui/option.svelte';
  import { roles, type Role } from '$lib/roles';
  import { t } from '$lib/i18n';

  let { value = $bindable() }: { value: Role } = $props();
  const name = $props.id();
</script>

<fieldset class="space-y-2">
  <legend class="mb-2 font-semibold">{t('What may this person do?')}</legend>
  {#each Object.entries(roles) as [key, role] (key)}
    <Option
      icon={role.icon}
      {name}
      title={role.title}
      text={role.text}
      checked={value === key}
      onselect={() => (value = key as Role)}
    />
  {/each}
</fieldset>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What one feature does with requests it catches. -->
<script lang="ts">
  import { modeNames, type Mode } from '$lib/apps';
  import Choice from '$lib/components/ui/choice.svelte';
  import { t } from '$lib/i18n';

  type Props = { value: Mode; about?: Record<Mode, string> };
  let {
    value = $bindable(),
    about = {
      block: t('Acts on the visitor. Only while the application itself is in Protect mode.'),
      detect: t('Only records what it would have done. A good way to start.'),
      off: t('Does nothing, but keeps these settings.'),
    },
  }: Props = $props();
  const options = (Object.entries(modeNames) as [Mode, string][]).map(([value, label]) => ({
    value,
    label,
  }));
</script>

<div>
  <p class="mb-1 font-semibold" aria-hidden="true">{t('Mode')}</p>
  <div class="flex">
    <Choice label={t('Mode')} {options} bind:value={() => value, (next) => (value = next as Mode)} />
  </div>
  <p class="mt-1 text-muted-foreground">{about[value]}</p>
</div>

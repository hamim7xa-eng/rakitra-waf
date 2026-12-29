<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A list of texts, one per line. -->
<script lang="ts">
  import Field from '$lib/components/ui/field.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    label: string;
    hint?: string;
    value: string[];
    required?: boolean;
    placeholder?: string;
  };
  let { label, hint, value = $bindable(), required, placeholder }: Props = $props();
  // Spaces and empty lines stay while someone is typing.
  // svelte-ignore state_referenced_locally
  let text = $state(value.join('\n'));
  const parse = (lines: string) =>
    lines
      .split(/[\n,]/)
      .map((line) => line.trim())
      .filter(Boolean);
</script>

<Field {label} hint={hint ?? t('One per line.')}>
  {#snippet control(id)}
    <textarea
      {id}
      class="field field-sizing-content py-2 font-mono text-xs/5"
      spellcheck="false"
      {required}
      {placeholder}
      bind:value={text}
      oninput={() => (value = parse(text))}
    ></textarea>
  {/snippet}
</Field>

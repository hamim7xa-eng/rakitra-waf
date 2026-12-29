<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Turns something on or off. -->
<script lang="ts">
  type Props = {
    label: string;
    hint?: string;
    checked: boolean;
    /** The label is only read aloud, because the text beside it says the same. */
    bare?: boolean;
    onchange?: (checked: boolean) => void;
  };
  let { label, hint, checked = $bindable(), bare = false, onchange }: Props = $props();
  const id = $props.id();
</script>

<div class="flex items-start justify-between gap-4">
  <div class={bare ? 'sr-only' : 'min-w-0'}>
    <label for={id} class="font-semibold">{label}</label>
    {#if hint}<p id="{id}-hint" class="max-w-prose text-muted-foreground">{hint}</p>{/if}
  </div>
  <input
    {id}
    type="checkbox"
    role="switch"
    class="switch"
    aria-describedby={hint && `${id}-hint`}
    bind:checked
    onchange={(event) => onchange?.(event.currentTarget.checked)}
  />
</div>

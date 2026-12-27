<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  type Props = {
    label: string;
    hint?: string;
    checked: boolean;
    onchange?: (checked: boolean) => void;
  };
  let { label, hint, checked = $bindable(), onchange }: Props = $props();
  const id = $props.id();
</script>

<div>
  <label class="inline-flex items-center gap-2">
    <input
      type="checkbox"
      aria-describedby={hint && id}
      bind:checked
      onchange={(event) => onchange?.(event.currentTarget.checked)}
    />
    {label}
  </label>
  {#if hint}<p {id} class="pl-5 text-muted-foreground">{hint}</p>{/if}
</div>

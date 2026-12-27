<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- One of a few values, all visible. -->
<script lang="ts">
  type Props = {
    label: string;
    options: { value: string; label: string }[];
    value: string;
    onchange?: () => void;
  };
  let { label, options, value = $bindable(), onchange }: Props = $props();
  const name = $props.id();
</script>

<fieldset class="flex flex-wrap rounded-control border bg-card">
  <legend class="sr-only">{label}</legend>
  {#each options as option (option.value)}
    <label
      class="flex min-h-10 cursor-pointer items-center rounded-control px-3 has-checked:bg-foreground has-checked:font-semibold has-checked:text-background has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
    >
      <input
        type="radio"
        class="sr-only"
        {name}
        value={option.value}
        bind:group={value}
        onchange={() => onchange?.()}
      />
      {option.label}
    </label>
  {/each}
</fieldset>

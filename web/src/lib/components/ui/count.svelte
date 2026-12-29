<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A number with its unit beside it. -->
<script lang="ts">
  import Field from '$lib/components/ui/field.svelte';

  type Props = {
    label: string;
    hint?: string;
    unit: string;
    min?: number;
    max?: number;
    value: number;
  };
  let { label, hint, unit, min = 1, max, value = $bindable() }: Props = $props();
</script>

<Field {label} {hint}>
  {#snippet control(id)}
    <div class="flex max-w-48">
      <input
        {id}
        type="number"
        class="field min-w-0 flex-1 rounded-r-none"
        {min}
        {max}
        required
        aria-describedby={hint ? `${id}-unit ${id}-hint` : `${id}-unit`}
        bind:value
      />
      <span
        id="{id}-unit"
        class="grid shrink-0 place-items-center rounded-r-control border border-l-0 border-muted-foreground bg-background px-3 text-muted-foreground"
        >{unit}</span
      >
    </div>
  {/snippet}
</Field>

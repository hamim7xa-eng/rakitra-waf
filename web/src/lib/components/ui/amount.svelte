<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A duration or a size. The server counts in seconds and bytes, people do not. -->
<script lang="ts">
  import Field from '$lib/components/ui/field.svelte';

  type Props = { label: string; hint?: string; kind: 'time' | 'size'; value: number };
  let { label, hint, kind, value = $bindable() }: Props = $props();
  const all: Record<'time' | 'size', [string, number][]> = {
    time: [
      ['seconds', 1],
      ['minutes', 60],
      ['hours', 3600],
      ['days', 86400],
    ],
    size: [
      ['bytes', 1],
      ['KB', 1024],
      ['MB', 1024 * 1024],
    ],
  };
  const units = $derived(all[kind]);
  // The largest unit without a fraction. After that, people choose it.
  // svelte-ignore state_referenced_locally
  let unit = $state<number>([...units].reverse().find(([, size]) => value >= size && value % size === 0)?.[1] ?? 1);
  // svelte-ignore state_referenced_locally
  let number = $state<number | null>(value / unit);

  function update() {
    if (number) value = Math.max(1, Math.round(number * unit));
  }
</script>

<Field {label} {hint}>
  {#snippet control(id)}
    <div class="flex">
      <input
        {id}
        type="number"
        class="field min-w-0 flex-1 rounded-r-none"
        min={kind === 'time' ? 1 : 0.001}
        step={kind === 'time' ? 1 : 'any'}
        required
        aria-describedby={hint && `${id}-hint`}
        bind:value={number}
        oninput={update}
      />
      <select
        class="field w-auto shrink-0 rounded-l-none border-l-0"
        aria-label="{label}, unit"
        bind:value={unit}
        onchange={update}
      >
        {#each units as [name, size] (name)}<option value={size}>{name}</option>{/each}
      </select>
    </div>
  {/snippet}
</Field>

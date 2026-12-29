<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Which HTTP methods something applies to. -->
<script lang="ts">
  type Props = {
    value: string[];
    /** What it means when none is chosen. */
    none?: string;
  };
  let { value = $bindable(), none = 'None chosen: applies to every method.' }: Props = $props();
  const known = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE'];
  // svelte-ignore state_referenced_locally
  const others = value.filter((method) => !known.includes(method));
</script>

<fieldset>
  <legend class="mb-1 font-semibold">Request methods</legend>
  <div class="flex flex-wrap gap-2">
    {#each [...known, ...others] as method (method)}
      <label
        class="flex min-h-9 cursor-pointer items-center rounded-control border px-3 font-mono text-xs/5 text-muted-foreground has-checked:border-brand has-checked:bg-brand/10 has-checked:text-brand has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
      >
        <input type="checkbox" class="sr-only" value={method} bind:group={value} />
        {method}
      </label>
    {/each}
  </div>
  <p class="mt-1 text-muted-foreground">
    {value.length ? `Applies to ${value.join(', ')} requests only.` : none}
  </p>
</fieldset>

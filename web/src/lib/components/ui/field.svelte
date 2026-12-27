<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLInputAttributes } from 'svelte/elements';
  import { cn } from '$lib/utils';

  type Props = HTMLInputAttributes & {
    label: string;
    hint?: string;
    /** Something else than a text field. It gets the id that belongs to the label. */
    control?: Snippet<[string]>;
  };
  let { label, hint, control, value = $bindable(), class: className, ...rest }: Props = $props();
  const id = $props.id();
</script>

<div class={cn('space-y-1', className)}>
  <label for={id} class="block font-semibold">{label}</label>
  {#if control}
    {@render control(id)}
  {:else}
    <input {id} bind:value aria-describedby={hint && `${id}-hint`} class="field" {...rest} />
  {/if}
  {#if hint}<p id="{id}-hint" class="text-muted-foreground">{hint}</p>{/if}
</div>

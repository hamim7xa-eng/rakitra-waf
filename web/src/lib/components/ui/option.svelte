<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- One of a few choices that need an explanation. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte';

  type Props = {
    icon: Component<{ class?: string }>;
    title: string;
    text: string;
    /** For example "Recommended". */
    tag?: string;
    /** The same for all choices of a question. */
    name: string;
    checked: boolean;
    disabled?: boolean;
    onselect: () => void;
    children?: Snippet;
  };
  let {
    icon: Icon,
    title,
    text,
    tag,
    name,
    checked,
    disabled = false,
    onselect,
    children,
  }: Props = $props();
  const id = $props.id();
</script>

<label
  class="flex cursor-pointer items-start gap-3 rounded-card border bg-card p-4 transition-colors hover:border-muted-foreground has-checked:border-brand has-checked:bg-[color-mix(in_srgb,var(--brand)_6%,var(--card))] has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand has-disabled:cursor-not-allowed has-disabled:opacity-60"
>
  <Icon class="mt-0.5 size-5 shrink-0 text-brand" />
  <span class="min-w-0 flex-1">
    <span class="flex flex-wrap items-center gap-x-2">
      <span id="{id}-title" class="font-semibold">{title}</span>
      {#if tag}
        <span class="rounded-full bg-brand/10 px-2 text-xs/5 font-semibold text-brand">{tag}</span>
      {/if}
    </span>
    <span id="{id}-text" class="mt-0.5 block text-muted-foreground">{text}</span>
    {@render children?.()}
  </span>
  <input
    type="radio"
    class="mt-1 size-4 shrink-0 accent-brand outline-none"
    {name}
    {checked}
    {disabled}
    aria-labelledby="{id}-title"
    aria-describedby="{id}-text"
    onchange={onselect}
  />
</label>

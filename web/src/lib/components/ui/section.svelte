<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A group of settings: what it is for, and then the settings. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte';
  import Card from '$lib/components/ui/card.svelte';

  type Props = {
    icon: Component<{ class?: string }>;
    title: string;
    about?: string;
    /** At the right of the title, for example a switch or a button. */
    action?: Snippet;
    children?: Snippet;
  };
  let { icon: Icon, title, about, action, children }: Props = $props();
</script>

<Card class="min-w-0">
  <div class="flex flex-wrap items-start gap-x-4 gap-y-3">
    <span class="grid size-10 shrink-0 place-items-center rounded-control bg-brand/10 text-brand">
      <Icon class="size-5" />
    </span>
    <div class="min-w-0 flex-1 basis-48">
      <h2 class="text-base/6 font-semibold">{title}</h2>
      {#if about}<p class="max-w-prose text-muted-foreground">{about}</p>{/if}
    </div>
    {@render action?.()}
  </div>
  {#if children}<div class="mt-5 space-y-5 not-has-[*]:hidden">{@render children()}</div>{/if}
</Card>

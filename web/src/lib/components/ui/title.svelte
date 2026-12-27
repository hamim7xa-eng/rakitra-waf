<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let { text, about, children }: { text: string; about?: string; children?: Snippet } = $props();
</script>

<div class="mb-6 flex flex-wrap items-end gap-4">
  <div class="min-w-0 flex-1 basis-64">
    <h1 class="text-page-title font-semibold">{text}</h1>
    {#if about}<p class="mt-1 text-muted-foreground">{about}</p>{/if}
  </div>
  {#if children}<div class="flex flex-wrap gap-2">{@render children()}</div>{/if}
</div>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import type { Resource } from '$lib/resource.svelte';

  type Props = {
    resource: Resource<T>;
    /** What to say when the list is empty. */
    empty?: string;
    children: Snippet<[T]>;
  };
  let { resource, empty, children }: Props = $props();
  const { data, error, updated } = $derived(resource);
  const time = (date: Date) =>
    date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
</script>

{#if error}
  <Notice kind="danger" class="mb-4">
    <div class="flex flex-wrap items-center gap-4">
      <p class="flex-1">
        {error}
        {#if updated}Last data from {time(updated)}.{/if}
      </p>
      <Button variant="outline" onclick={resource.refresh}>Try again</Button>
    </div>
  </Notice>
{/if}
{#if data !== undefined}
  {#if empty && Array.isArray(data) && data.length === 0}
    <Card class="py-10 text-center text-muted-foreground">{empty}</Card>
  {:else}
    {@render children(data)}
  {/if}
{:else if !error}
  <div role="status" class="h-36 animate-pulse rounded-card border bg-card">
    <span class="sr-only">Loading</span>
  </div>
{/if}

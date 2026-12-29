<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Brand from '$lib/components/brand.svelte';
  import { findPage, navigation } from '$lib/navigation';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { cn } from '$lib/utils';

  let { onnavigate }: { onnavigate?: () => void } = $props();
  /** Someone may not be able to open the first page of a menu, or any of them. */
  const sections = $derived(
    navigation.flatMap((section) => {
      const first = section.pages.find((page) => !page.scope || session.can(page.scope));
      return first ? [{ section, path: first.path }] : [];
    }),
  );
  const current = $derived(findPage(router.path).section);
</script>

<Brand class="px-3 py-4" />
<nav aria-label="Main menu">
  <ul class="space-y-1">
    {#each sections as { section, path } (section.label)}
      <li>
        <a
          href={path}
          aria-current={current === section ? 'page' : undefined}
          onclick={(event) => {
            router.follow(event);
            onnavigate?.();
          }}
          class={cn(
            'flex min-h-10 items-center gap-3 rounded-control px-3 hover:bg-border/50',
            current === section && 'bg-background font-semibold text-brand',
          )}
        >
          <section.icon size={18} aria-hidden="true" />
          {section.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import LogOut from '@lucide/svelte/icons/log-out';
  import Menu from '@lucide/svelte/icons/menu';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import { message } from '$lib/api/client';
  import Bell from '$lib/components/bell.svelte';
  import Sidebar from '$lib/components/sidebar.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { findPage } from '$lib/navigation';
  import { router } from '$lib/router.svelte';
  import { roleNames, session } from '$lib/session.svelte';
  import { theme, themeNames } from '$lib/theme.svelte';
  import { cn } from '$lib/utils';

  let drawer = $state<HTMLDialogElement>();
  let error = $state('');
  const { section, page } = $derived(findPage(router.path));
  const ThemeIcon = $derived({ system: Monitor, light: Sun, dark: Moon }[theme.current]);

  /** On a phone the tabs do not all fit. */
  const reveal = (tab: HTMLElement) =>
    tab.scrollIntoView?.({ block: 'nearest', inline: 'center' });

  async function logout() {
    try {
      await session.logout();
    } catch (problem) {
      error = message(problem);
    }
  }
</script>

<svelte:head><title>{page?.label ?? 'Not found'} · Rakitra WAF</title></svelte:head>

<a
  href="#content"
  class="sr-only focus:not-sr-only focus:absolute focus:z-10 focus:bg-card focus:p-3"
>
  Skip to content
</a>

<div class="min-h-dvh md:grid md:grid-cols-[240px_1fr]">
  <aside class="hidden border-r bg-card px-3 md:block"><Sidebar /></aside>

  <!-- A modal dialog keeps keyboard focus inside the menu and closes with Escape. -->
  <dialog
    bind:this={drawer}
    aria-label="Menu"
    class="m-0 h-dvh max-h-none w-64 border-r bg-card px-3 text-foreground backdrop:bg-black/50"
    onclick={(event) => event.target === drawer && drawer?.close()}
  >
    <Sidebar onnavigate={() => drawer?.close()} />
  </dialog>

  <div class="min-w-0">
    <header class="flex items-center gap-1 border-b bg-card px-4 py-2">
      <Button
        variant="ghost"
        class="px-2.5 md:hidden"
        aria-label="Open menu"
        onclick={() => drawer?.showModal()}
      >
        <Menu size={20} aria-hidden="true" />
      </Button>
      <span class="ml-auto"></span>
      {#if session.can('events:read')}<Bell />{/if}
      <Button
        variant="ghost"
        class="px-2.5 font-normal"
        aria-label={`Theme: ${themeNames[theme.current]}. Change theme`}
        onclick={() => theme.next()}
      >
        <ThemeIcon size={18} aria-hidden="true" />
      </Button>
      <p class="min-w-0 truncate px-2">
        {session.me?.name}
        <span class="text-muted-foreground">({roleNames[session.me?.role ?? ''] ?? ''})</span>
      </p>
      <Button variant="ghost" class="px-2.5 font-normal" onclick={logout}>
        <LogOut size={18} aria-hidden="true" />
        <span class="sr-only sm:not-sr-only">Sign out</span>
      </Button>
    </header>

    {#if section && section.pages.length > 1}
      <nav aria-label={section.label} class="overflow-x-auto border-b bg-card px-4 md:px-8">
        <ul class="flex gap-6">
          {#each section.pages as tab (tab.path)}
            {#if !tab.scope || session.can(tab.scope)}
              <li>
                <a
                  href={tab.path}
                  onclick={router.follow}
                  aria-current={tab === page ? 'page' : undefined}
                  {@attach tab === page && reveal}
                  class={cn(
                    'block border-b-2 border-transparent py-3 whitespace-nowrap hover:text-brand',
                    tab === page && 'border-brand font-semibold text-brand',
                  )}
                >
                  {tab.label}
                </a>
              </li>
            {/if}
          {/each}
        </ul>
      </nav>
    {/if}

    <!-- The dashboard uses the whole width, for the map. -->
    <main
      id="content"
      tabindex="-1"
      class={cn('mx-auto max-w-6xl p-4 outline-none md:p-8', page?.path === '/' && 'max-w-[1600px]')}
    >
      {#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
      {#if !page}
        <Title text="Page not found" />
        <a href="/" class="text-brand underline" onclick={router.follow}>Back to Home</a>
      {:else if page.scope && !session.can(page.scope)}
        <Title
          text={page.label}
          about={session.me?.apps.length
            ? 'You do not have access to this page. Your account is only for some applications.'
            : 'Your role does not have access to this page.'}
        />
      {:else if !page.load}
        <Title text={page.label} about="Not available in this development version yet." />
      {:else}
        {#key page.path}
          {#await page.load()}
            <p role="status" class="text-muted-foreground">Loading…</p>
          {:then { default: Page }}
            <Page />
          {:catch}
            <Notice kind="danger">The page failed to load. Reload your browser.</Notice>
          {/await}
        {/key}
      {/if}
    </main>
  </div>
</div>

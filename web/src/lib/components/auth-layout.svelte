<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W01 and W02: a dark panel next to a form. On phones: a dark header above a sheet. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Brand from '$lib/components/brand.svelte';
  import LanguageChoice from '$lib/components/language-choice.svelte';

  type Props = {
    title: string;
    text: string;
    aside: Snippet;
    /** Only on phones, where the panel is hidden. */
    progress?: Snippet;
    onsubmit: (event: SubmitEvent) => void;
    children: Snippet;
  };
  let { title, text, aside, progress, onsubmit, children }: Props = $props();
</script>

<main class="auth flex min-h-dvh flex-col lg:grid lg:grid-cols-2">
  <aside
    class="dark sticky top-0 hidden min-h-dvh flex-col justify-between gap-6 self-start overflow-hidden border-r bg-background py-10 text-foreground lg:flex"
  >
    <Brand class="px-10" />
    {@render aside()}
  </aside>

  <div class="flex flex-1 flex-col bg-[#15161a] lg:items-center lg:justify-center lg:bg-background lg:p-12">
    <div class="rise flex w-full flex-1 flex-col lg:max-w-[400px] lg:flex-none">
      <header class="p-6 text-[#f4f5f8] lg:p-0 lg:text-foreground">
        <div class="dark mb-10 lg:hidden">
          <Brand />
          {@render progress?.()}
        </div>
        {#key title}
          <div class="rise">
            <h1 class="text-page-title font-semibold tracking-tight">{title}</h1>
            <p class="mt-2 text-base/6 text-[#a9afbc] lg:text-muted-foreground">{text}</p>
          </div>
        {/key}
      </header>
      <form
        {onsubmit}
        class="flex flex-1 flex-col rounded-t-panel bg-card p-6 lg:mt-8 lg:flex-none lg:rounded-none lg:bg-transparent lg:p-0"
      >
        {@render children()}
        <div class="mt-8 text-muted-foreground"><LanguageChoice /></div>
      </form>
    </div>
  </div>
</main>

<style>
  /* Secondary text and lines of these screens, from their wireframe. */
  .auth {
    --muted-foreground: #5a6070;
    --border: #d5d9e2;
  }
  :global(.dark) .auth,
  .auth .dark {
    --muted-foreground: #a9afbc;
    --border: #34363d;
  }
  .auth :global(.field) {
    border-color: var(--border);
  }
  .auth :global(.field:hover) {
    border-color: var(--muted-foreground);
  }
  @media (prefers-reduced-motion: no-preference) {
    .auth :global(.rise) {
      animation: rise 0.5s cubic-bezier(0.2, 0.8, 0.2, 1) backwards;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }
</style>

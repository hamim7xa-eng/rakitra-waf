<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The answer of a page in one sentence, before the details. -->
<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Info from '@lucide/svelte/icons/info';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import type { Snippet } from 'svelte';
  import Card from '$lib/components/ui/card.svelte';

  type Props = {
    look: 'good' | 'warning' | 'danger' | 'neutral';
    title: string;
    text?: string;
    /** At the right, for example a button. */
    action?: Snippet;
    children?: Snippet;
  };
  let { look, title, text, action, children }: Props = $props();
  const looks = {
    good: { icon: CircleCheck, color: 'bg-success/10 text-success' },
    warning: { icon: TriangleAlert, color: 'bg-warning/10 text-warning' },
    danger: { icon: CircleAlert, color: 'bg-danger/10 text-danger' },
    neutral: { icon: Info, color: 'bg-info/10 text-info' },
  };
  const { icon: Icon, color } = $derived(looks[look]);
</script>

<Card>
  <div class="flex flex-wrap items-center gap-x-4 gap-y-3">
    <span class={['grid size-12 shrink-0 place-items-center rounded-full', color]}>
      <Icon class="size-6" aria-hidden="true" />
    </span>
    <div class="min-w-0 flex-1 basis-56">
      <h2 class="text-lg/6 font-semibold wrap-anywhere">{title}</h2>
      {#if text}<p class="mt-0.5 max-w-prose wrap-anywhere text-muted-foreground">{text}</p>{/if}
    </div>
    {#if action}<div class="flex flex-wrap gap-2">{@render action()}</div>{/if}
  </div>
  {#if children}<div class="mt-5 not-has-[*]:hidden">{@render children()}</div>{/if}
</Card>

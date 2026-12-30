<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import { onMount, type Snippet } from 'svelte';
  import Button from '$lib/components/ui/button.svelte';
  import { cn } from '$lib/utils';
  import { t } from '$lib/i18n';

  type Props = {
    title: string;
    onclose: () => void;
    /** At the right side of the window, for details. */
    drawer?: boolean;
    /** Closing would lose something that is shown only once. */
    keep?: boolean;
    children: Snippet;
  };
  let { title, onclose, drawer = false, keep = false, children }: Props = $props();
  let dialog = $state<HTMLDialogElement>();
  const id = $props.id();
  onMount(() => dialog?.showModal());
</script>

<!-- A modal dialog keeps keyboard focus inside, and gives it back when it closes. -->
<dialog
  bind:this={dialog}
  aria-labelledby={id}
  {onclose}
  oncancel={(event) => keep && event.preventDefault()}
  class={cn(
    'overflow-y-auto border bg-card p-5 text-foreground backdrop:bg-black/50',
    drawer
      ? 'my-0 mr-0 ml-auto h-dvh max-h-none w-full max-w-2xl'
      : 'm-auto max-h-[90dvh] w-full max-w-xl rounded-panel',
  )}
>
  <div class="mb-4 flex items-start gap-4">
    <h2 {id} class="flex-1 text-section-title font-semibold wrap-anywhere">{title}</h2>
    {#if !keep}
      <Button
        variant="ghost"
        class="-mt-1 -mr-2 px-2.5"
        aria-label={t('Close')}
        onclick={() => dialog?.close()}
      >
        <X size={20} aria-hidden="true" />
      </Button>
    {/if}
  </div>
  {@render children()}
</dialog>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Button from '$lib/components/ui/button.svelte';
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';

  type Props = { label: string; busyLabel: string; busy: boolean; disabled?: boolean };
  let { label, busyLabel, busy, disabled = false }: Props = $props();
</script>

<Button type="submit" class="group mt-6 h-12 w-full transition-colors" disabled={busy || disabled}>
  {#if busy}
    <LoaderCircle class="size-4 animate-spin" aria-hidden="true" />
    {busyLabel}
  {:else}
    {label}
    <ArrowRight class="size-4 transition-transform group-hover:translate-x-0.5" aria-hidden="true" />
  {/if}
</Button>

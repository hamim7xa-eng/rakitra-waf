<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cn } from '$lib/utils';

  type Props = { kind: 'danger' | 'warning' | 'success' | 'info'; children: Snippet; class?: string };
  let { kind, children, class: className }: Props = $props();
  const looks = {
    danger: ['border-danger', 'text-danger', '✕'],
    warning: ['border-warning', 'text-warning', '⚠'],
    success: ['border-success', 'text-success', '✓'],
    info: ['border-border', 'text-muted-foreground', 'ℹ'],
  };
  const [border, color, symbol] = $derived(looks[kind]);
</script>

<div
  role={kind === 'success' || kind === 'info' ? 'status' : 'alert'}
  class={cn('flex gap-3 rounded-card border bg-card p-3', border, className)}
>
  <span class={color} aria-hidden="true">{symbol}</span>
  <div class="min-w-0 flex-1">{@render children()}</div>
</div>

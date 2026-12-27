<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import { cn } from '$lib/utils';

  type Props = HTMLButtonAttributes & { variant?: 'primary' | 'outline' | 'ghost' };
  let { variant = 'primary', class: className, children, ...rest }: Props = $props();

  const variants = {
    primary: 'bg-primary text-primary-foreground hover:bg-primary/90',
    outline: 'border bg-card hover:bg-background',
    ghost: 'hover:bg-border/50',
  };
</script>

<button
  type="button"
  class={cn(
    'inline-flex min-h-10 shrink-0 items-center justify-center gap-2 rounded-control px-4 font-semibold whitespace-nowrap disabled:opacity-50',
    variants[variant],
    className,
  )}
  {...rest}
>
  {@render children?.()}
</button>

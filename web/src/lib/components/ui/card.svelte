<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import type { HTMLAttributes } from 'svelte/elements';
  import { cn } from '$lib/utils';

  let { class: className, children, ...rest }: HTMLAttributes<HTMLElement> = $props();
</script>

<section class={cn('rounded-card border bg-card p-5', className)} {...rest}>
  {@render children?.()}
</section>

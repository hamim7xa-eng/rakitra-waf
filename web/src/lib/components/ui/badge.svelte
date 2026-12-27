<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { badges, type BadgeName } from '$lib/badges';
  import { cn } from '$lib/utils';

  let { name }: { name: BadgeName } = $props();
  const badge = $derived(badges[name]);
</script>

<span
  class={cn('inline-block rounded-full border px-2 text-xs/5 whitespace-nowrap', badge.color)}
>
  {badge.symbol}
  {badge.text}
</span>

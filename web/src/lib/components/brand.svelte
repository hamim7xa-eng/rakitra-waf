<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The horizontal logo from the design file: one for each background. -->
<script lang="ts">
  import { cn } from '$lib/utils';

  let { class: className }: { class?: string } = $props();
</script>

<div class={cn(className)}>
  <img src="/logo-light.svg" alt="Rakitra WAF" width="450" height="97" class="h-8 w-auto dark:hidden" />
  <img src="/logo-dark.svg" alt="Rakitra WAF" width="450" height="97" class="hidden h-8 w-auto dark:block" />
</div>

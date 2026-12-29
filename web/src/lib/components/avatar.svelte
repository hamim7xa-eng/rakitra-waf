<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { initials } from '$lib/roles';

  let { name, dim = false }: { name: string; dim?: boolean } = $props();
</script>

<span
  aria-hidden="true"
  class={[
    'grid size-10 shrink-0 place-items-center rounded-full font-semibold',
    dim ? 'bg-border text-muted-foreground' : 'bg-brand/10 text-brand',
  ]}>{initials(name)}</span
>

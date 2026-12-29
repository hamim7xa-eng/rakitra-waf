<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  let { name }: { name: string } = $props();
</script>

<span
  class="grid size-11 shrink-0 place-items-center rounded-card bg-brand/10 text-base/6 font-semibold text-brand uppercase"
  aria-hidden="true">{name.slice(0, 1)}</span
>

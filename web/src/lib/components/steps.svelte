<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- How something is done, at the top of a page. -->
<script lang="ts">
  let { steps }: { steps: [title: string, text: string][] } = $props();
</script>

<ol class="mb-6 grid gap-x-6 gap-y-4 md:grid-cols-3">
  {#each steps as [title, text], index (title)}
    <li class="flex gap-3">
      <span
        class="grid size-7 shrink-0 place-items-center rounded-full bg-brand/10 font-semibold text-brand"
        >{index + 1}</span
      >
      <div>
        <p class="font-semibold">{title}</p>
        <p class="text-muted-foreground">{text}</p>
      </div>
    </li>
  {/each}
</ol>

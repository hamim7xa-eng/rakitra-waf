<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  let { text }: { text: string } = $props();
  const color = (line: string) =>
    line.startsWith('+') ? 'text-success' : line.startsWith('-') ? 'text-danger' : '';
</script>

<pre
  class="overflow-x-auto rounded-control border bg-background p-3 font-mono text-xs/4">{#each text.split('\n') as line, index (index)}<span
      class={color(line)}>{line + '\n'}</span
    >{/each}</pre>

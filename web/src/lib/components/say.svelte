<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A sentence with other elements in it: `Go to <link>the page</link>.` Each name is a snippet that
     gets the words between the marks. `b` and `code` are known. A translation can move them. Values
     are put in last, so what they contain is never a mark. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fill } from '$lib/i18n';

  type Props = { text: string; values?: Record<string, unknown> } & Record<string, unknown>;
  let { text, values = {}, ...marks }: Props = $props();

  const parts = $derived(
    text.split(/(<(\w+)>[^]*?<\/\2>)/g).flatMap((part, index, all) => {
      // Every mark is followed by its name, which the pattern also catches.
      if (index % 3 === 2) return [];
      const name = index % 3 === 1 ? all[index + 1] : undefined;
      const words = name ? part.slice(name.length + 2, -(name.length + 3)) : part;
      return [{ name, text: fill(words, values) }];
    }),
  );
  const snippet = (name = '') => marks[name] as Snippet<[string]> | undefined;
</script>

{#each parts as { name, text }, index (index)}{const mark = $derived(snippet(name))}{#if mark}{@render mark(text)}{:else if name === 'b'}<strong>{text}</strong>{:else if name === 'code'}<span class="font-mono text-xs/4 wrap-anywhere">{text}</span>{:else}{text}{/if}{/each}

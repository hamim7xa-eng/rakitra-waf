<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A rule as text. The line with a problem is marked. -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { text: string; problem?: Schemas['RuleText']; oncheck: (text: string) => void };
  let { text = $bindable(), problem, oncheck }: Props = $props();
  const id = $props.id();
  const lines = $derived(text.split('\n').length);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const check = () => {
    clearTimeout(timer);
    timer = setTimeout(() => oncheck(text), 400);
  };
  $effect(() => () => clearTimeout(timer));
</script>

<div>
  <label for={id} class="mb-1 block font-semibold">{t('YAML')}</label>
  <div class="flex overflow-x-auto rounded-control border border-muted-foreground bg-card py-2 font-mono text-xs/5">
    <ol aria-hidden="true" class="shrink-0 border-r px-2 text-right text-muted-foreground select-none">
      {#each { length: lines }, index (index)}
        {#if problem?.error && problem.line === index + 1}
          <li class="font-semibold text-danger">✕ {index + 1}</li>
        {:else}
          <li>{index + 1}</li>
        {/if}
      {/each}
    </ol>
    <textarea
      {id}
      class="field-sizing-content min-h-60 flex-1 resize-none bg-transparent px-3 whitespace-pre"
      rows={Math.max(lines, 12)}
      wrap="off"
      spellcheck="false"
      autocapitalize="off"
      aria-invalid={Boolean(problem?.error)}
      aria-describedby="{id}-problem"
      bind:value={text}
      oninput={check}
    ></textarea>
  </div>
  <p id="{id}-problem" role="alert" class="mt-1 whitespace-pre-wrap text-danger">
    {#if problem?.error}
      ✕ {problem.line ? t('Line {line}: ', { line: problem.line }) : ''}{said(problem.error)}
    {/if}
  </p>
</div>

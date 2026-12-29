<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- What a language model gets to see. -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import { t } from '$lib/i18n';

  type Props = {
    facts: Schemas['Fact'][];
    names: Schemas['KnownAs'][];
    /** The start of the ids, so that a reason can point to its fact. */
    id?: string;
  };
  let { facts, names, id }: Props = $props();
</script>

<ol class="space-y-3">
  {#each facts as fact (fact.number)}
    <li
      id={id && `${id}-${fact.number}`}
      tabindex="-1"
      class="scroll-mt-4 rounded-control border bg-background p-3"
    >
      <p class="font-semibold wrap-anywhere">
        <span class="font-normal text-muted-foreground">{t('Fact {number}', { number: fact.number })}</span>
        {fact.about}
      </p>
      <ul class="mt-1 space-y-0.5 font-mono text-xs/5">
        {#each fact.lines as line, index (index)}<li class="wrap-anywhere">{line}</li>{/each}
      </ul>
    </li>
  {/each}
</ol>
{#if names.length}
  <div class="mt-4">
    <p class="font-semibold">{t('Who is who')}</p>
    <p class="text-muted-foreground">{t('Only you see this. It is never sent.')}</p>
    <dl class="mt-1 grid grid-cols-[auto_1fr] gap-x-4 gap-y-0.5 text-xs/5">
      {#each names as known (known.alias)}
        <dt class="text-muted-foreground">{known.alias}</dt>
        <dd class="font-mono wrap-anywhere">{known.name}</dd>
      {/each}
    </dl>
  </div>
{/if}

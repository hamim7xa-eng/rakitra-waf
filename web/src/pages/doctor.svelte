<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W30 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  const findings = new Resource(() => ask(api.GET('/api/v1/doctor')));
  let busy = $state(false);

  async function again() {
    busy = true;
    await findings.refresh();
    busy = false;
  }
</script>

<Title text="Doctor" about="Looks for ways to get around the protection. Changes nothing.">
  <Button onclick={again} disabled={busy}>{busy ? 'Checking…' : 'Check now'}</Button>
</Title>
{#if findings.updated}
  <p class="mb-4 text-muted-foreground">Last run: {formatTime(findings.updated.getTime())}</p>
{/if}
<Load resource={findings}>
  {#snippet children(list)}
    <ul class="space-y-3">
      {#each list as finding, index (index)}
        <li>
          <Card class="space-y-2">
            <h2 class="flex flex-wrap items-center gap-2 font-semibold">
              <Badge name={badge(finding.level)} />
              {finding.title}
              {#if finding.app}<span class="font-normal text-muted-foreground">{finding.app}</span>{/if}
            </h2>
            <p class="wrap-anywhere">{finding.evidence}</p>
            {#if finding.impact}<p><strong>Impact:</strong> {finding.impact}</p>{/if}
            {#if finding.fix}<p><strong>Fix:</strong> {finding.fix}</p>{/if}
          </Card>
        </li>
      {/each}
    </ul>
  {/snippet}
</Load>

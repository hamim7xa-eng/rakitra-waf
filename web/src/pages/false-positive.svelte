<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W16 -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  const groups = new Resource(() => ask(api.GET('/api/v1/false-positives')));
  let open = $state('');
  let error = $state('');

  async function isAttack(id: string) {
    error = '';
    try {
      const params = { path: { id } };
      await ask(api.POST('/api/v1/events/{id}/judge', { params, body: { verdict: 'attack' } }));
      await groups.refresh();
    } catch (problem) {
      error = message(problem);
    }
  }
</script>

<Title
  text="False positives"
  about="Similar blocks from the last seven days that may be mistakes. Nothing is allowed automatically."
/>
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={groups} empty="Nothing to review.">
  {#snippet children(list)}
    <ul class="space-y-3">
      {#each list as group (group.example)}
        <li>
          <Card class="space-y-2">
            <h2 class="font-semibold wrap-anywhere">
              {group.app}: {group.method}
              <span class="font-mono text-xs/4">{group.path}</span>, {group.location}
            </h2>
            <p>
              Rule <span class="font-mono text-xs/4">{group.rule}</span>,
              {formatNumber(group.events)} times from {formatNumber(group.clients)} IPs, last
              {formatTime(group.last)}.
            </p>
            <p>Suspected because {group.why}.</p>
            <div class="flex flex-wrap gap-2">
              <Button variant="outline" onclick={() => (open = group.example)}>View example</Button>
              <Button
                variant="outline"
                disabled={!session.can('events:write')}
                onclick={() => isAttack(group.example)}>This is an attack</Button
              >
            </div>
          </Card>
        </li>
      {/each}
    </ul>
  {/snippet}
</Load>
{#if open}
  <EventDetail id={open} onclose={() => (open = '')} onchange={groups.refresh} />
{/if}

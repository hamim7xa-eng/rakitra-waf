<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- EZ-13. A model proposes, the replay checks, a person decides. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import ReplayResult from '$lib/components/replay-result.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  const suggestions = new Resource(() => ask(api.GET('/api/v1/suggestions')));
  const mayWrite = $derived(session.can('config:write'));
  let error = $state('');
  let busy = $state(false);

  async function change(action: () => Promise<unknown>) {
    error = '';
    busy = true;
    try {
      await action();
    } catch (problem) {
      error = message(problem);
    }
    busy = false;
    await suggestions.refresh();
  }
  const propose = () => change(() => ask(api.POST('/api/v1/suggestions', { body: { app: null } })));
  const approve = (id: number) =>
    change(() =>
      ask(api.POST('/api/v1/suggestions/{id}/approve', { params: { path: { id } } })),
    );
  const remove = (id: number) =>
    change(() => ask(api.POST('/api/v1/suggestions/{id}/remove', { params: { path: { id } } })));
</script>

<Title
  text="AI suggestions"
  about="A model suggests rules, which are then tried against recorded requests. Nothing takes effect without your approval."
/>
{#if error}<div class="mb-4"><Notice kind="danger">{error}</Notice></div>{/if}
<Load resource={suggestions}>
  {#snippet children(data)}
  {#if !data.enabled}
    <Card>
      <p>This feature is off. Turn it on in the <code>ai</code> section of the configuration.</p>
    </Card>
  {:else}
    <Card class="mb-4">
      <p class="mb-3">
        Model: {data.model}
        {data.provider === 'claude'
          ? '(Claude API: masked request data is sent to Anthropic)'
          : '(local)'}
      </p>
      {#if mayWrite}
        <Button disabled={busy} onclick={propose}>{busy ? 'Waiting…' : 'Ask for suggestions'}</Button>
      {/if}
    </Card>
    {#each data.items as item (item.id)}
      <Card class="mb-4 space-y-3">
        <p>{item.reason}</p>
        <pre class="overflow-x-auto text-xs/4">{JSON.stringify(item.rule, null, 2)}</pre>
        {#if item.problem}<Notice kind="warning">{item.problem}</Notice>{/if}
        {#if item.replay}<ReplayResult result={item.replay} />{/if}
        {#if mayWrite}
          <div class="space-x-2">
            <Button disabled={busy || !item.passed} onclick={() => approve(item.id)}>
              Approve (detect mode)
            </Button>
            <Button variant="outline" disabled={busy} onclick={() => remove(item.id)}>Discard</Button>
          </div>
        {/if}
      </Card>
    {:else}
      <p class="text-muted-foreground">No suggestions yet.</p>
    {/each}
  {/if}
  {/snippet}
</Load>

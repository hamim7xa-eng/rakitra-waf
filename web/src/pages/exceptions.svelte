<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W17, the list -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  type Item = Schemas['Exception'];
  let all = $state(false);
  const exceptions = new Resource(() => ask(api.GET('/api/v1/exceptions')));
  const shown = $derived(exceptions.data?.filter((item) => all || item.state === 'active') ?? []);
  let asking = $state.raw<{ item: Item; action: 'extend' | 'revoke' }>();
  let days = $state(7);

  async function change() {
    if (!asking) return;
    const params = { path: { id: asking.item.id } };
    if (asking.action === 'extend') {
      const body = { expires_hours: days * 24 };
      await ask(api.POST('/api/v1/exceptions/{id}/extend', { params, body }));
    } else {
      await ask(api.POST('/api/v1/exceptions/{id}/revoke', { params }));
    }
    await exceptions.refresh();
  }
</script>

<Title text="Exceptions" about="Created from an event under Activity. All of them expire.">
  <label class="flex min-h-10 items-center gap-2">
    <input type="checkbox" bind:checked={all} /> Show expired
  </label>
</Title>
<Load resource={exceptions}>
  {#snippet children()}
    {#if shown.length === 0}
      <p class="text-muted-foreground">No active exceptions.</p>
    {:else}
      <table class="table">
        <thead>
          <tr><th>Scope</th><th>Reason</th><th>Status</th><th>Used</th><th>Manage</th></tr>
        </thead>
        <tbody>
          {#each shown as item (item.id)}
            <tr>
              <td>
                <strong>{item.app}</strong>
                <span class="font-mono text-xs/4">{item.methods.join(', ')} {item.path}</span><br />
                {item.location ?? 'Whole request'}, rule
                <span class="font-mono text-xs/4">{item.rules.join(', ')}</span>
              </td>
              <td data-label="Reason">{item.reason}<br />by {item.owner}</td>
              <td data-label="Status">
                <Badge name={badge(item.state)} /><br />until {formatTime(item.expires)}
              </td>
              <td data-label="Used">{formatNumber(item.used)} times</td>
              <td>
                {#if item.state === 'active' && session.can('exceptions:write')}
                  <div class="flex flex-wrap gap-2">
                    <Button variant="outline" onclick={() => (asking = { item, action: 'extend' })}>
                      Extend
                    </Button>
                    <Button variant="outline" onclick={() => (asking = { item, action: 'revoke' })}>
                      Revoke
                    </Button>
                  </div>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/snippet}
</Load>

{#if asking}
  <Confirm
    title={`${asking.action === 'extend' ? 'Extend' : 'Revoke'} exception ${asking.item.id}`}
    action={asking.action === 'extend' ? 'Extend' : 'Revoke'}
    onclose={() => (asking = undefined)}
    onconfirm={change}
  >
    {#if asking.action === 'extend'}
      <Field label="Valid for, counted from now">
        {#snippet control(id)}
          <select {id} class="field" bind:value={days}>
            {#each [7, 30, 90] as option (option)}<option value={option}>{option} days</option>{/each}
          </select>
        {/snippet}
      </Field>
    {:else}
      <p>Requests that got through because of this exception will be inspected again as usual.</p>
    {/if}
  </Confirm>
{/if}

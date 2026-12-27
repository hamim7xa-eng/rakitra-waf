<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- OP-13. Read only: nodes are added with `rakitra-waf cluster add-node`. -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  const cluster = new Resource(() => ask(api.GET('/api/v1/cluster')));
</script>

<Title text="Cluster" about="One server holds the configuration, the others run it." />
<Load resource={cluster}>
  {#snippet children(data)}
  {#if !data.role}
    <Card>
      <p>This server stands alone. To use several servers, fill in the <code>cluster</code> section of
        configuration.</p>
    </Card>
  {:else}
    {#if data.problem}<div class="mb-4"><Notice kind="warning">{data.problem}</Notice></div>{/if}
    <Card class="mb-4">
      <p>Role: <strong>{data.role === 'controller' ? 'controller' : 'node'}</strong></p>
      <p>Configuration version: <code>{data.revision.slice(0, 12) || '-'}</code></p>
      {#if data.controller}
        <p>Controller: {data.controller}</p>
        <p>Last check-in: {data.synced ? formatTime(data.synced) : 'never'}</p>
      {/if}
    </Card>
    {#if data.role === 'controller'}
      <table class="table">
        <thead><tr><th>Node</th><th>State</th><th>Last seen</th><th>Version</th></tr></thead>
        <tbody>
          {#each data.nodes as node (node.name)}
            <tr>
              <td>{node.name}</td>
              <td data-label="State">
                {node.current ? 'Up to date' : 'Behind'}{node.problem ? `: ${node.problem}` : ''}
              </td>
              <td data-label="Last seen">
                {node.seen ? formatTime(node.seen) : 'not connected yet'}
              </td>
              <td data-label="Version">{node.version || '-'}</td>
            </tr>
          {:else}
            <tr><td colspan="4">No nodes in <code>cluster.nodes</code> yet.</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/if}
  {/snippet}
</Load>

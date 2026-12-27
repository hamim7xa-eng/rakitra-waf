<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W20 and W23: rule sets such as CRS, virtual patches and threat feeds. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  const sets = new Resource(() => ask(api.GET('/api/v1/rule-sets')));
  const feeds = new Resource(() => ask(api.GET('/api/v1/feeds')));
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
    await feeds.refresh();
  }
  const check = () => change(() => ask(api.POST('/api/v1/feeds/patches/check')));
  const set = (id: string, mode: string | null) =>
    change(() =>
      ask(api.POST('/api/v1/feeds/patches/{id}', { params: { path: { id } }, body: { mode } })),
    );
</script>

{#if error}<p role="alert" class="mb-4">{error}</p>{/if}

<Card class="mb-4">
  <h2 class="text-section-title font-semibold">Rule sets</h2>
  <p class="mb-3 text-muted-foreground">
    OWASP CRS and ModSecurity rules. Added through <code>rule_sets</code> in the configuration.
  </p>
  <Load resource={sets}>
    {#each sets.data ?? [] as item (item.id)}
      <p class="font-semibold">
        {item.id}: {item.rules} rules, paranoia {item.paranoia}, mode {item.mode}
      </p>
      {#if item.error}<p role="alert">{item.error}</p>{/if}
      {#if item.skipped.length}
        <details class="mb-2">
          <summary>Unused lines: {item.skipped.length}</summary>
          <ul>
            {#each item.skipped as line, index (index)}
              <li>{line.file}:{line.line}: {line.reason}</li>
            {/each}
          </ul>
        </details>
      {/if}
    {:else}
      <p class="text-muted-foreground">None yet.</p>
    {/each}
  </Load>
</Card>

<Load resource={feeds}>
  <Card class="mb-4">
    <div class="mb-3 flex items-start justify-between gap-4">
      <div>
        <h2 class="text-section-title font-semibold">Virtual patch</h2>
        <p class="text-muted-foreground">
          Signed package version {feeds.data?.patch_version ?? 0}. Nothing is installed
          automatically.
        </p>
      </div>
      {#if mayWrite}
        <Button variant="outline" disabled={busy} onclick={check}>Check packages</Button>
      {/if}
    </div>
    <table class="table">
      <thead><tr><th>Patch</th><th>State</th><th>Manage</th></tr></thead>
      <tbody>
        {#each feeds.data?.patches ?? [] as patch (patch.id)}
          <tr>
            <td>{patch.name}<br /><span class="text-muted-foreground">{patch.id}</span></td>
            <td>{patch.applied ?? 'not installed'}{patch.changed ? ', new version available' : ''}</td>
            <td class="space-x-2">
              {#if mayWrite}
                <Button variant="outline" disabled={busy} onclick={() => set(patch.id, 'detect')}>
                  Detect
                </Button>
                <Button variant="outline" disabled={busy} onclick={() => set(patch.id, 'block')}>
                  Block
                </Button>
                {#if patch.applied}
                  <Button variant="outline" disabled={busy} onclick={() => set(patch.id, null)}>
                    Lepas
                  </Button>
                {/if}
              {/if}
            </td>
          </tr>
        {:else}
          <tr><td colspan="3">No patches yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </Card>
  <Card>
    <h2 class="mb-3 text-section-title font-semibold">Threat feeds</h2>
    {#each feeds.data?.threat ?? [] as feed (feed.name)}
      <p>{feed.name}: {feed.addresses} addresses, mode {feed.mode}</p>
    {:else}
      <p class="text-muted-foreground">None yet. Added through <code>feeds.threat</code>.</p>
    {/each}
  </Card>
</Load>

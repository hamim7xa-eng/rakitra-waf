<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W33 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Once from '$lib/components/once.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  /** The server refuses to limit the others to some applications. */
  const rights = [
    { scope: 'apps:read', label: 'View applications', perApp: true },
    { scope: 'apps:mode', label: 'Change application mode', perApp: true },
    { scope: 'rules:read', label: 'View rules', perApp: true },
    { scope: 'access:read', label: 'View IP lists', perApp: true },
    { scope: 'access:write', label: 'Change IP lists', perApp: true },
    { scope: 'events:read', label: 'View events', perApp: true },
    { scope: 'events:write', label: 'Judge events', perApp: true },
    { scope: 'exceptions:read', label: 'View exceptions', perApp: true },
    { scope: 'exceptions:write', label: 'Change exceptions', perApp: true },
    { scope: 'replay', label: 'Run replay', perApp: true },
    { scope: 'config:read', label: 'View configuration', perApp: false },
    { scope: 'config:write', label: 'Change configuration', perApp: false },
    { scope: 'doctor:read', label: 'Run doctor', perApp: false },
    { scope: 'audit:read', label: 'View the audit log', perApp: false },
    { scope: 'backup:write', label: 'Create, download, and restore backups', perApp: false },
    { scope: 'update:write', label: 'Check for and prepare updates', perApp: false },
  ];
  const tokens = new Resource(() => ask(api.GET('/api/v1/tokens')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  let adding = $state(false);
  let name = $state('');
  let scopes = $state<string[]>([]);
  let chosen = $state<string[]>([]);
  let days = $state(90);
  let error = $state('');
  let created = $state('');
  let revoking = $state.raw<Schemas['ApiToken']>();

  async function add(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      const body = { name, scopes, apps: chosen, expires_days: days };
      created = (await ask(api.POST('/api/v1/tokens', { body }))).token;
      adding = false;
      name = '';
      scopes = [];
      chosen = [];
      await tokens.refresh();
    } catch (problem) {
      error = message(problem);
    }
  }

  async function revoke() {
    if (!revoking) return;
    await ask(api.POST('/api/v1/tokens/{id}/revoke', { params: { path: { id: revoking.id } } }));
    await tokens.refresh();
  }
</script>

<Title text="API tokens" about="For programs, with the narrowest permissions possible.">
  <Button onclick={() => (adding = true)}>Create token</Button>
</Title>
<Load resource={tokens} empty="No tokens yet.">
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Name</th><th>Permissions</th><th>Status</th><th>Last used</th><th>Manage</th></tr>
      </thead>
      <tbody>
        {#each list as token (token.id)}
          <tr>
            <td><strong>{token.name}</strong><br />by {token.creator}</td>
            <td data-label="Permissions">
              <span class="font-mono text-xs/4">{token.scopes.join(', ')}</span><br />
              {token.apps.length ? token.apps.join(', ') : 'All applications'}
            </td>
            <td data-label="Status">
              <Badge name={badge(token.state)} /><br />until {formatTime(token.expires)}
            </td>
            <td data-label="Last used">
              {token.last_used ? formatTime(token.last_used) : 'Never'}
            </td>
            <td>
              {#if token.state === 'active'}
                <Button variant="outline" onclick={() => (revoking = token)}>Revoke</Button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/snippet}
</Load>

{#if adding}
  <Dialog title="Create token" onclose={() => (adding = false)}>
    <form onsubmit={add} class="space-y-4">
      <Field label="Name" hint="For example, the program that will use it." required bind:value={name} />
      <fieldset>
        <legend class="font-semibold">Permissions</legend>
        <div class="mt-1 grid gap-1 sm:grid-cols-2">
          {#each rights as { scope, label, perApp } (scope)}
            <label class="flex items-center gap-2">
              <input
                type="checkbox"
                value={scope}
                disabled={!perApp && chosen.length > 0}
                bind:group={scopes}
              />
              {label}
            </label>
          {/each}
        </div>
      </fieldset>
      {#if apps.data?.length}
        <fieldset>
          <legend class="font-semibold">Limit to applications</legend>
          <p class="text-muted-foreground">Leave empty for all applications.</p>
          <div class="mt-1 flex flex-wrap gap-x-4 gap-y-1">
            {#each apps.data as app (app.name)}
              <label class="flex items-center gap-2">
                <input
                  type="checkbox"
                  value={app.name}
                  bind:group={chosen}
                  onchange={() =>
                    chosen.length &&
                    (scopes = scopes.filter(
                      (scope) => rights.find((right) => right.scope === scope)?.perApp,
                    ))}
                />
                {app.name}
              </label>
            {/each}
          </div>
        </fieldset>
      {/if}
      <Field label="Expires after">
        {#snippet control(id)}
          <select {id} class="field" bind:value={days}>
            {#each [7, 30, 90, 365] as option (option)}<option value={option}>{option} days</option>{/each}
          </select>
        {/snippet}
      </Field>
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex justify-end">
        <Button type="submit" disabled={scopes.length === 0}>Create</Button>
      </div>
    </form>
  </Dialog>
{/if}
{#if created}
  <Once
    title="New token"
    secret={created}
    about="Shown only once. Send it in the Authorization: Bearer header."
    onclose={() => (created = '')}
  />
{/if}
{#if revoking}
  <Confirm
    title={`Revoke token ${revoking.name}`}
    action="Revoke"
    name={revoking.name}
    onclose={() => (revoking = undefined)}
    onconfirm={revoke}
  >
    <p>Programs using it lose access immediately. A revoked token cannot be enabled again.</p>
  </Confirm>
{/if}

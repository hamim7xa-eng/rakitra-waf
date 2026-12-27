<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W32 -->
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
  import { roleNames, session } from '$lib/session.svelte';

  type User = Schemas['User'];
  const users = new Resource(() => ask(api.GET('/api/v1/users')));
  const isOwn = (user: User) => user.email === session.me?.name;
  let inviting = $state(false);
  let asking = $state.raw<{ user: User; action: 'reset' | 'disable' | 'enable' }>();
  let invited = $state.raw<{ token: string; email: string }>();
  let email = $state('');
  let role = $state('viewer');
  let error = $state('');
  let failed = $state('');

  async function invite(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      const { token } = await ask(api.POST('/api/v1/users/invite', { body: { email, role, name: null } }));
      invited = { token, email };
      inviting = false;
      email = '';
    } catch (problem) {
      error = message(problem);
    }
  }

  async function setRole(user: User, role: string) {
    failed = '';
    try {
      const params = { path: { id: user.id } };
      await ask(api.POST('/api/v1/users/{id}/role', { params, body: { role } }));
    } catch (problem) {
      failed = message(problem);
    }
    // Also puts the old role back when it was refused.
    await users.refresh();
  }

  async function change() {
    if (!asking) return;
    const { user, action } = asking;
    const params = { path: { id: user.id } };
    if (action === 'reset') {
      const { token } = await ask(api.POST('/api/v1/users/{id}/reset', { params }));
      invited = { token, email: user.email };
    } else if (action === 'disable') {
      await ask(api.POST('/api/v1/users/{id}/disable', { params }));
    } else {
      await ask(api.POST('/api/v1/users/{id}/enable', { params }));
    }
    await users.refresh();
  }

  const actions = { reset: 'Reset account', disable: 'Disable', enable: 'Enable' };
  const effects = {
    reset: 'The password, MFA, and all sessions stop working immediately. You get a token to give to this person.',
    disable: 'All their sessions end, and they cannot sign in until the account is enabled again.',
    enable: 'They can sign in again with their old password and MFA.',
  };
</script>

<Title text="Users" about="Everyone chooses their own password and MFA.">
  <Button onclick={() => (inviting = true)}>Invite</Button>
</Title>
{#if failed}<Notice kind="danger" class="mb-4">{failed}</Notice>{/if}
<Load resource={users}>
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>User</th><th>Role</th><th>Status</th><th>Last sign-in</th><th>Manage</th></tr>
      </thead>
      <tbody>
        {#each list as user (user.id)}
          <tr>
            <td><strong>{user.name}</strong><br />{user.email}{isOwn(user) ? ' (you)' : ''}</td>
            <td data-label="Role">
              <select
                class="field w-auto"
                aria-label={`Role of ${user.email}`}
                value={user.role}
                disabled={isOwn(user)}
                onchange={(event) => setRole(user, event.currentTarget.value)}
              >
                {#each Object.entries(roleNames) as [value, label] (value)}
                  <option {value}>{label}</option>
                {/each}
              </select>
            </td>
            <td data-label="Status"><Badge name={badge(user.state)} /></td>
            <td data-label="Last sign-in">
              {user.last_login ? formatTime(user.last_login) : 'Never'}
            </td>
            <td>
              <div class="flex flex-wrap gap-2">
                <Button
                  variant="outline"
                  disabled={isOwn(user)}
                  onclick={() => (asking = { user, action: 'reset' })}>Reset</Button
                >
                <Button
                  variant="outline"
                  disabled={isOwn(user)}
                  onclick={() =>
                    (asking = { user, action: user.state === 'disabled' ? 'enable' : 'disable' })}
                >
                  {user.state === 'disabled' ? 'Enable' : 'Disable'}
                </Button>
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/snippet}
</Load>

{#if inviting}
  <Dialog title="Invite user" onclose={() => (inviting = false)}>
    <form onsubmit={invite} class="space-y-4">
      <Field label="Email" type="email" autocomplete="off" required bind:value={email} />
      <Field label="Role">
        {#snippet control(id)}
          <select {id} class="field" bind:value={role}>
            <option value="viewer">Viewer: read only</option>
            <option value="operator">Operator: manages events and exceptions</option>
            <option value="admin">Admin: everything, including configuration and users</option>
          </select>
        {/snippet}
      </Field>
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex justify-end"><Button type="submit">Create invitation</Button></div>
    </form>
  </Dialog>
{/if}
{#if asking}
  <Confirm
    title={`${actions[asking.action]}: ${asking.user.email}`}
    action={actions[asking.action]}
    name={asking.action === 'enable' ? undefined : asking.user.email}
    onclose={() => (asking = undefined)}
    onconfirm={change}
  >
    <p>{effects[asking.action]}</p>
  </Confirm>
{/if}
{#if invited}
  <Once
    title="Invitation token"
    secret={invited.token}
    about={`Give this token to ${invited.email} over a safe channel. They open /setup on this panel and enter it. Valid for 24 hours, single use.`}
    onclose={() => (invited = undefined)}
  />
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W32 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AppChoice from '$lib/components/app-choice.svelte';
  import Avatar from '$lib/components/avatar.svelte';
  import Once from '$lib/components/once.svelte';
  import RoleChoice from '$lib/components/role-choice.svelte';
  import Snippet from '$lib/components/snippet.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { isRole, roles, type Role } from '$lib/roles';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';

  type User = Schemas['User'];
  const users = new Resource(() => ask(api.GET('/api/v1/users')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const names = $derived(apps.data?.map(({ name }) => name) ?? []);
  const isOwn = (user: User) => user.email === session.me?.name;
  let inviting = $state(false);
  let asking = $state.raw<{ user: User; action: 'reset' | 'disable' | 'enable' }>();
  let invited = $state.raw<{ token: string; email: string }>();
  let email = $state('');
  let role = $state<Role>('viewer');
  let reach = $state('all');
  let chosen = $state<string[]>([]);
  /** An admin always has all applications. */
  const limited = $derived(role !== 'admin' && reach === 'some');
  const allowed = $derived(limited ? $state.snapshot(chosen) : []);
  const incomplete = $derived(limited && chosen.length === 0);
  let error = $state('');
  let changing = $state.raw<User>();
  let done = $state('');

  const changed = $derived(
    role !== changing?.role ||
      [...allowed].sort().join('\n') !== [...(changing?.apps ?? [])].sort().join('\n'),
  );

  async function invite(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      const body = { email, role, name: null, apps: allowed };
      const { token } = await ask(api.POST('/api/v1/users/invite', { body }));
      invited = { token, email };
      inviting = false;
      email = '';
    } catch (problem) {
      error = message(problem);
    }
  }

  async function setRole(event: SubmitEvent) {
    event.preventDefault();
    if (!changing) return;
    error = '';
    try {
      const params = { path: { id: changing.id } };
      const body = { role, apps: allowed };
      await ask(api.POST('/api/v1/users/{id}/role', { params, body }));
      done = allowed.length
        ? t('{name} is now {role} for {apps}.', { name: changing.name, role: roles[role].title, apps: allowed.join(', ') })
        : t('{name} is now {role} for all applications.', { name: changing.name, role: roles[role].title });
      changing = undefined;
      await users.refresh();
    } catch (problem) {
      error = message(problem);
    }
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

  const actions = {
    reset: t('Reset sign-in'),
    disable: t('Turn account off'),
    enable: t('Turn account on'),
  };
  const effects = {
    reset:
      t('For someone who lost their password or phone. They are signed out everywhere, and the old password and authenticator app stop working. You get a code for them to start again.'),
    disable: t('They are signed out everywhere, and cannot sign in until you turn the account on again.'),
    enable: t('They can sign in again with their old password and authenticator app.'),
  };
  const looks: Record<string, { symbol: string; text: string; color: string }> = {
    active: { symbol: '●', text: t('Can sign in'), color: 'text-success' },
    reset: { symbol: '◐', text: t('Has to choose a new password'), color: 'text-warning' },
    disabled: { symbol: '○', text: t('Turned off'), color: 'text-muted-foreground' },
  };
  const page = `${location.origin}/setup`;
  const nearby = ['127.0.0.1', 'localhost', '[::1]'].includes(location.hostname);

  function open(user?: User) {
    error = done = '';
    role = isRole(user?.role) ? user.role : 'viewer';
    reach = user?.apps.length ? 'some' : 'all';
    chosen = [...(user?.apps ?? [])];
    if (user) changing = user;
    else inviting = true;
  }
</script>

<Title
  text={t('Users')}
  about={t('People who may open this panel. Everyone gets their own account, so that you can see who did what.')}
>
  <Button onclick={() => open()}>{t('Invite someone')}</Button>
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
<Load resource={users}>
  {#snippet children(list)}
    <ul class="rounded-card border bg-card" aria-label={t('Users')}>
      {#each list as user (user.id)}
        {const look = $derived(looks[user.state])}
        <li class="flex flex-wrap items-center gap-x-6 gap-y-3 border-t p-5 first:border-t-0">
          <div class="flex min-w-0 flex-1 basis-60 items-center gap-3">
            <Avatar name={user.name || user.email} dim={user.state === 'disabled'} />
            <div class="min-w-0">
              <p class="flex flex-wrap items-center gap-x-2">
                <strong class="wrap-anywhere">{user.name}</strong>
                {#if isOwn(user)}
                  <span class="rounded-full bg-brand/10 px-2 text-xs/5 font-semibold text-brand">{t('You')}</span>
                {/if}
              </p>
              <p class="wrap-anywhere text-muted-foreground">{user.email}</p>
            </div>
          </div>
          <div class="min-w-0 flex-1 basis-48">
            <p class="font-semibold">{isRole(user.role) ? roles[user.role].title : user.role}</p>
            <p class="text-muted-foreground wrap-anywhere">
              {user.apps.length ? t('Only {value}', { value: user.apps.join(', ') }) : t('All applications')}
            </p>
            <p class={look?.color}>
              <span aria-hidden="true">{look?.symbol}</span>
              {look?.text ?? user.state}
            </p>
          </div>
          <p
            class="flex-1 basis-40 text-muted-foreground"
            title={user.last_login ? formatExact(user.last_login) : undefined}
          >
            {user.last_login ? t('Signed in {last_login}', { last_login: formatAway(user.last_login) }) : t('Never signed in')}
            {#if user.sessions > 1}<br />{n(user.sessions, 'Now signed in on 1 device', 'Now signed in on {count} devices')}{/if}
          </p>
          <div class="flex flex-wrap gap-2 lg:w-76 lg:justify-end">
            {#if isOwn(user)}
              <p class="text-muted-foreground">{t('Another admin can change your account.')}</p>
            {:else if user.state === 'disabled'}
              {@render action(user, 'enable', t('Turn on'))}
            {:else}
              {@render action(user, 'disable', t('Turn off'))}
              {@render action(user, 'reset', t('Reset'))}
              <Button
                variant="outline"
                aria-label={t('Change the access of {name}', { name: user.name })}
                onclick={() => open(user)}>{t('Change access')}</Button
              >
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    <h2 class="mt-8 mb-3 text-section-title font-semibold">{t('What each role may do')}</h2>
    <dl class="grid gap-3 md:grid-cols-3">
      {#each Object.values(roles) as { icon: Icon, title, text } (title)}
        <div class="rounded-card border bg-card p-5">
          <dt class="flex items-center gap-2 font-semibold">
            <Icon class="size-5 text-brand" aria-hidden="true" />{title}
          </dt>
          <dd class="mt-1 text-muted-foreground">{text}</dd>
        </div>
      {/each}
    </dl>
  {/snippet}
</Load>

{#snippet action(user: User, action: 'reset' | 'disable' | 'enable', text: string)}
  <Button
    variant={action === 'enable' ? 'outline' : 'ghost'}
    aria-label="{actions[action]}: {user.name}"
    onclick={() => (asking = { user, action })}>{text}</Button
  >
{/snippet}

{#snippet reachable()}
  {#if role === 'admin'}
    <p class="text-muted-foreground">{t('An admin always has all applications.')}</p>
  {:else}
    <AppChoice {names} bind:reach bind:chosen />
  {/if}
{/snippet}

{#if inviting}
  <Dialog title={t('Invite someone')} onclose={() => (inviting = false)}>
    <form onsubmit={invite} class="space-y-5">
      <Field
        label={t('Their email')}
        hint={t('They sign in with it. No email is sent.')}
        type="email"
        autocomplete="off"
        required
        bind:value={email}
      />
      <RoleChoice bind:value={role} />
      {@render reachable()}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex justify-end">
        <Button type="submit" disabled={incomplete}>{t('Make the invitation')}</Button>
      </div>
    </form>
  </Dialog>
{/if}
{#if changing}
  <Dialog title={t('Change the access of {name}', { name: changing.name })} onclose={() => (changing = undefined)}>
    <form onsubmit={setRole} class="space-y-5">
      <RoleChoice bind:value={role} />
      {@render reachable()}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex justify-end">
        <Button type="submit" disabled={incomplete || !changed}>{t('Change access')}</Button>
      </div>
    </form>
  </Dialog>
{/if}
{#if asking}
  <Confirm
    title={`${actions[asking.action]}: ${asking.user.name}`}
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
    title={t('Give this code to {email}', { email: invited.email })}
    secret={invited.token}
    about={t('It is shown only once, works once, and ends after 24 hours. Send it in a way that others cannot read.')}
    onclose={() => (invited = undefined)}
  >
    <div class="space-y-2">
      <p>{t('They open this address, enter the code, and choose their own password:')}</p>
      <Snippet text={page} />
      {#if nearby}
        <p class="text-warning">
          {t('⚠ This address only works on this server. For others, first open remote access, or use an SSH tunnel.')}
        </p>
      {/if}
    </div>
  </Once>
{/if}

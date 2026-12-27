<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W10: rate limits, login protection and who is locked out. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import { modeNames, type Mode, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  type Props = { settings: Settings; name: string };
  let { settings = $bindable(), name }: Props = $props();
  type Rate = Settings['rate_limits'][number];
  type Login = Settings['login_protection'][number];
  const modes = Object.entries(modeNames) as [Mode, string][];

  // Absent while there are none.
  const rates = $derived(settings.rate_limits ?? []);
  const logins = $derived(settings.login_protection ?? []);

  const list = (text: string) => text.split(/[\s,]+/).filter(Boolean);

  let rate = $state<{ index: number; rule: Rate; methods: string }>();
  const editRate = (index: number, rule: Rate) => {
    const copy = $state.snapshot(rule) as Rate;
    rate = { index, rule: copy, methods: copy.methods.join(', ') };
  };
  const addRate = () =>
    editRate(rates.length, {
      name: '',
      path: '/*',
      methods: [],
      key: 'ip',
      requests: 300,
      seconds: 60,
      mode: 'detect',
      action: 'block',
    });

  function saveRate(event: SubmitEvent) {
    event.preventDefault();
    if (!rate) return;
    const { index, rule, methods } = rate;
    rule.methods = list(methods.toUpperCase());
    settings.rate_limits ??= [];
    settings.rate_limits[index] = rule;
    rate = undefined;
  }

  let login = $state<{ index: number; rule: Login; methods: string; statuses: string }>();
  const editLogin = (index: number, rule: Login) => {
    const copy = $state.snapshot(rule) as Login;
    login = {
      index,
      rule: copy,
      methods: copy.methods.join(', '),
      statuses: copy.failure_status.join(', '),
    };
  };
  const addLogin = () =>
    editLogin(logins.length, {
      name: 'login',
      path: '/login',
      methods: ['POST'],
      failure_status: [401, 403],
      username_field: null,
      attempts: 5,
      seconds: 600,
      lock_seconds: 900,
      mode: 'detect',
    });

  function saveLogin(event: SubmitEvent) {
    event.preventDefault();
    if (!login) return;
    const { index, rule, methods, statuses } = login;
    rule.methods = list(methods.toUpperCase());
    rule.failure_status = list(statuses).map(Number);
    rule.username_field ||= null;
    settings.login_protection ??= [];
    settings.login_protection[index] = rule;
    login = undefined;
  }

  const params = $derived({ path: { name } });
  const locks = new Resource(() => ask(api.GET('/api/v1/apps/{name}/locks', { params })));
  let error = $state('');

  async function unlock(id: string) {
    error = '';
    try {
      const path = { name, id };
      await ask(api.POST('/api/v1/apps/{name}/locks/{id}/unlock', { params: { path } }));
    } catch (problem) {
      error = message(problem);
    }
    await locks.refresh();
  }
</script>

<Card>
  <div class="mb-3 flex items-start justify-between gap-4">
    <div>
      <h2 class="text-section-title font-semibold">Rate limits</h2>
      <p class="text-muted-foreground">
        Detect mode only records who would be refused, so you can try out the numbers.
      </p>
    </div>
    <Button variant="outline" onclick={addRate}>+ Rule</Button>
  </div>
  {#if rates.length === 0}
    <p class="text-muted-foreground">No limits yet.</p>
  {:else}
    <table class="table">
      <thead>
        <tr><th>Name</th><th>Matches</th><th>Limit</th><th>Action</th><th>Manage</th></tr>
      </thead>
      <tbody>
        {#each rates as item, index (index)}
          <tr>
            <td>{item.name}</td>
            <td data-label="Matches" class="font-mono text-xs/5">{item.path}</td>
            <td data-label="Limit">{item.requests} per {item.seconds} s per {item.key}</td>
            <td data-label="Action">
              {modeNames[item.mode]}{item.action === 'challenge' ? ', challenge' : ''}
            </td>
            <td>
              <div class="flex flex-wrap gap-2">
                <Button variant="outline" onclick={() => editRate(index, item)}>Edit</Button>
                <Button variant="outline" onclick={() => settings.rate_limits.splice(index, 1)}>
                  Delete
                </Button>
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</Card>

<Card>
  <div class="mb-3 flex items-start justify-between gap-4">
    <div>
      <h2 class="text-section-title font-semibold">Login protection</h2>
      <p class="text-muted-foreground">Temporarily locks out clients that fail to sign in too often.</p>
    </div>
    <Button variant="outline" onclick={addLogin}>+ Rule</Button>
  </div>
  {#if logins.length === 0}
    <p class="text-muted-foreground">Login pages are not protected yet.</p>
  {:else}
    <table class="table">
      <thead>
        <tr><th>Name</th><th>Path</th><th>Limit</th><th>Mode</th><th>Manage</th></tr>
      </thead>
      <tbody>
        {#each logins as item, index (index)}
          <tr>
            <td>{item.name}</td>
            <td data-label="Path" class="font-mono text-xs/5">{item.path}</td>
            <td data-label="Limit">
              {item.attempts} failures in {item.seconds} s, lock {item.lock_seconds} s
            </td>
            <td data-label="Mode">{modeNames[item.mode]}</td>
            <td>
              <div class="flex flex-wrap gap-2">
                <Button variant="outline" onclick={() => editLogin(index, item)}>Edit</Button>
                <Button
                  variant="outline"
                  onclick={() => settings.login_protection.splice(index, 1)}>Delete</Button
                >
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</Card>

<Card>
  <div class="mb-3 flex items-start justify-between gap-4">
    <h2 class="text-section-title font-semibold">Locked out now</h2>
    <Button variant="outline" onclick={locks.refresh}>Reload</Button>
  </div>
  {#if error}<Notice kind="danger" class="mb-3">{error}</Notice>{/if}
  <Load resource={locks}>
    {#snippet children(data)}
      {#if data.length === 0}
        <p class="text-muted-foreground">Nothing is locked out.</p>
      {:else}
        <ul class="space-y-2">
          {#each data as lock (lock.id)}
            <li class="flex flex-wrap items-center gap-3">
              <span class="flex-1">
                {lock.rule}: <span class="font-mono text-xs/4">{lock.address}</span>, account
                {lock.account}, {lock.seconds_left} s left
              </span>
              {#if session.can('apps:mode')}
                <Button variant="outline" onclick={() => unlock(lock.id)}>Unlock</Button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/snippet}
  </Load>
</Card>

{#if rate}
  <Dialog title="Rate limit" onclose={() => (rate = undefined)}>
    <form onsubmit={saveRate} class="space-y-4">
      <Field label="Name" pattern="[a-z0-9\-]+" required bind:value={rate.rule.name} />
      <Field label="Path" pattern="/.*" required bind:value={rate.rule.path} />
      <Field label="Method" hint="Empty means all." bind:value={rate.methods} />
      <Field
        label="Counted per"
        hint="ip, or header:name. The client chooses header values, so add a per-IP limit as well."
        required
        bind:value={rate.rule.key}
      />
      <Field label="Maximum requests" type="number" min="1" bind:value={rate.rule.requests} />
      <Field label="Within (seconds)" type="number" min="1" bind:value={rate.rule.seconds} />
      <Field label="Mode">
        {#snippet control(id)}
          {#if rate}
            <select {id} class="field" bind:value={rate.rule.mode}>
              {#each modes as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          {/if}
        {/snippet}
      </Field>
      <Field label="Over the limit">
        {#snippet control(id)}
          {#if rate}
            <select {id} class="field" bind:value={rate.rule.action}>
              <option value="block">Refused (429)</option>
              <option value="challenge">Asked to pass a challenge</option>
            </select>
          {/if}
        {/snippet}
      </Field>
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={() => (rate = undefined)}>Cancel</Button>
        <Button type="submit">Save to draft</Button>
      </div>
    </form>
  </Dialog>
{/if}

{#if login}
  <Dialog title="Login protection" onclose={() => (login = undefined)}>
    <form onsubmit={saveLogin} class="space-y-4">
      <Field label="Name" pattern="[a-z0-9\-]+" required bind:value={login.rule.name} />
      <Field label="Path" pattern="/.*" required bind:value={login.rule.path} />
      <Field label="Method" bind:value={login.methods} />
      <Field
        label="Failure status"
        hint="The application's response to a failed login. Applications that answer 200 are not detected."
        required
        bind:value={login.statuses}
      />
      <Field
        label="Field username"
        hint="A form or JSON field. Empty: counted per IP only."
        bind:value={
          () => login?.rule.username_field ?? '',
          (value) => login && (login.rule.username_field = value)
        }
      />
      <Field label="Attempts" type="number" min="1" max="100" bind:value={login.rule.attempts} />
      <Field label="Within (seconds)" type="number" min="1" bind:value={login.rule.seconds} />
      <Field label="Lock (seconds)" type="number" min="1" bind:value={login.rule.lock_seconds} />
      <Field label="Mode">
        {#snippet control(id)}
          {#if login}
            <select {id} class="field" bind:value={login.rule.mode}>
              {#each modes as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          {/if}
        {/snippet}
      </Field>
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={() => (login = undefined)}>Cancel</Button>
        <Button type="submit">Save to draft</Button>
      </div>
    </form>
  </Dialog>
{/if}

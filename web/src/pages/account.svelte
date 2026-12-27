<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { roleNames, session } from '$lib/session.svelte';

  let current = $state('');
  let password = $state('');
  let repeated = $state('');
  let error = $state('');
  let done = $state('');
  let busy = $state(false);
  const codes = $derived(session.me?.recovery_codes ?? 0);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    if (password !== repeated) {
      error = 'The two new passwords do not match.';
      return;
    }
    busy = true;
    try {
      const body = { current, password };
      done = (await ask(api.POST('/api/v1/auth/password', { body }))).message;
      current = password = repeated = '';
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Title text="My account" />
<div class="space-y-4">
  <Card>
    <dl class="grid gap-5 sm:grid-cols-3">
      <div>
        <dt class="text-muted-foreground">Email</dt>
        <dd class="mt-1 font-semibold wrap-anywhere">{session.me?.name}</dd>
      </div>
      <div>
        <dt class="text-muted-foreground">Role</dt>
        <dd class="mt-1 font-semibold">{roleNames[session.me?.role ?? '']}</dd>
      </div>
      <div>
        <dt class="text-muted-foreground">Recovery codes left</dt>
        <dd class="mt-1 font-semibold">{codes}</dd>
      </div>
    </dl>
    {#if codes < 3}
      <Notice kind="warning" class="mt-4">
        You are running out of recovery codes. Ask another admin to reset your account to get new ones.
      </Notice>
    {/if}
  </Card>
  <Card>
    <h2 class="text-section-title font-semibold">Change password</h2>
    <form onsubmit={submit} class="mt-4 max-w-md space-y-4">
      <Field
        label="Current password"
        type="password"
        autocomplete="current-password"
        required
        bind:value={current}
      />
      <Field
        label="New password"
        hint="At least 12 characters."
        type="password"
        autocomplete="new-password"
        minlength={12}
        required
        bind:value={password}
      />
      <Field
        label="Repeat new password"
        type="password"
        autocomplete="new-password"
        required
        bind:value={repeated}
      />
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      <Button type="submit" disabled={busy}>Change</Button>
    </form>
  </Card>
</div>

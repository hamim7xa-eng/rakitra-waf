<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W02 -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import Brand from '$lib/components/brand.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';

  let email = $state('');
  let password = $state('');
  let ticket = $state('');
  let code = $state('');
  let recovery = $state(false);
  let error = $state('');
  let busy = $state(false);

  const focus = (field: HTMLElement) => field.focus();

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      if (!ticket) {
        const body = { email, password };
        ticket = (await ask(api.POST('/api/v1/auth/login', { body }))).ticket;
        password = '';
      } else {
        await ask(api.POST('/api/v1/auth/verify', { body: { ticket, code } }));
        await session.load();
      }
    } catch (problem) {
      error = message(problem);
      code = '';
    } finally {
      busy = false;
    }
  }

  function restart() {
    ticket = code = error = '';
    recovery = false;
  }
</script>

<svelte:head><title>Sign in · Rakitra WAF</title></svelte:head>

<main class="grid min-h-dvh place-items-center p-4">
  <Card class="w-full max-w-sm rounded-panel p-6">
    <Brand />
    <h1 class="mt-4 text-section-title font-semibold">{ticket ? 'Verification' : 'Sign in'}</h1>
    <form onsubmit={submit} class="mt-4 space-y-4">
      {#if session.ended && !error && !ticket}
        <Notice kind="warning">Your session expired. Sign in again.</Notice>
      {/if}
      {#if !ticket}
        <Field label="Email" type="email" autocomplete="username" required bind:value={email} />
        <Field
          label="Password"
          type="password"
          autocomplete="current-password"
          required
          bind:value={password}
        />
      {:else}
        {#key recovery}
          <Field
            label={recovery ? 'Recovery code' : '6-digit code'}
            hint={recovery ? undefined : 'From your authenticator app.'}
            inputmode={recovery ? 'text' : 'numeric'}
            autocomplete="one-time-code"
            {@attach focus}
            required
            bind:value={code}
          />
        {/key}
      {/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <Button type="submit" class="w-full" disabled={busy}>
        {ticket ? 'Verify' : 'Sign in'}
      </Button>
      {#if ticket}
        <div class="flex justify-between gap-4">
          <button type="button" class="link" onclick={() => (recovery = !recovery)}>
            {recovery ? 'Use an authenticator code' : 'Use a recovery code'}
          </button>
          <button type="button" class="link" onclick={restart}>Start over</button>
        </div>
      {:else}
        <a href="/setup" class="link" onclick={router.follow}>Have an invitation token?</a>
      {/if}
    </form>
  </Card>
</main>

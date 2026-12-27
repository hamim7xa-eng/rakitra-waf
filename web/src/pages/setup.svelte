<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W01, also for people who were invited or whose account was reset. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Brand from '$lib/components/brand.svelte';
  import Qr from '$lib/components/qr.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { download } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';

  const steps = ['Token', 'Account', 'MFA', 'Recovery codes'];
  let step = $state(0);
  let token = $state('');
  let invitation = $state.raw<Schemas['Invitation']>();
  let name = $state('');
  let email = $state('');
  let password = $state('');
  let repeated = $state('');
  let authenticator = $state.raw<Schemas['Authenticator']>();
  let code = $state('');
  let enrolled = $state.raw<Schemas['Enrolled']>();
  let saved = $state(false);
  let error = $state('');
  let busy = $state(false);

  async function next(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    if (step === 1 && password !== repeated) {
      error = 'The two passwords do not match.';
      return;
    }
    busy = true;
    try {
      if (step === 0) {
        invitation = await ask(api.POST('/api/v1/auth/invitation', { body: { token } }));
        name = invitation.name ?? '';
        email = invitation.email ?? '';
      } else if (step === 1) {
        const body = { token, name, email, password };
        authenticator = await ask(api.POST('/api/v1/auth/enroll', { body }));
        password = repeated = '';
      } else if (step === 2) {
        enrolled = await ask(api.POST('/api/v1/auth/confirm', { body: { token, code } }));
      } else {
        await session.load();
        router.go('/');
        return;
      }
      step += 1;
    } catch (problem) {
      error = message(problem);
      code = '';
    } finally {
      busy = false;
    }
  }

  const save = () =>
    download(
      'rakitra-waf-recovery-codes.txt',
      `Rakitra WAF recovery codes for ${enrolled?.email}\n\n${enrolled?.recovery_codes.join('\n')}\n`,
      'text/plain',
    );
</script>

<svelte:head><title>Set up your account · Rakitra WAF</title></svelte:head>

<main class="grid min-h-dvh place-items-center p-4">
  <Card class="w-full max-w-lg rounded-panel p-6">
    <Brand />
    <h1 class="mt-4 text-section-title font-semibold">Set up your account</h1>
    <ol class="mt-3 flex flex-wrap gap-x-5 gap-y-1">
      {#each steps as label, index (label)}
        <li
          aria-current={index === step ? 'step' : undefined}
          class={index === step ? 'font-semibold text-brand' : 'text-muted-foreground'}
        >
          {index < step ? '✓' : index + 1}
          {label}
        </li>
      {/each}
    </ol>
    <form onsubmit={next} class="mt-5 space-y-4">
      {#if step === 0}
        <Field
          label="Token setup"
          hint={session.state === 'setup'
            ? 'Run `sudo rakitra-waf init --web` on the server to get one.'
            : 'From the admin who invited you. Can be used once.'}
          autocomplete="off"
          spellcheck="false"
          required
          bind:value={token}
        />
      {:else if step === 1}
        <Field label="Name" autocomplete="name" required bind:value={name} />
        <Field
          label="Email"
          type="email"
          autocomplete="username"
          required
          readonly={Boolean(invitation?.email)}
          bind:value={email}
        />
        <Field
          label="Password"
          hint="At least 12 characters. A few random words are stronger and easier to remember."
          type="password"
          autocomplete="new-password"
          minlength={12}
          required
          bind:value={password}
        />
        <Field
          label="Repeat password"
          type="password"
          autocomplete="new-password"
          required
          bind:value={repeated}
        />
      {:else if step === 2 && authenticator}
        <p>Scan this with your authenticator app, then type the code it shows.</p>
        <Qr rows={authenticator.qr} />
        <p>
          Or type this key:
          <span class="font-mono text-xs/4 break-all select-all">{authenticator.secret}</span>
        </p>
        <Field
          label="6-digit code"
          inputmode="numeric"
          autocomplete="one-time-code"
          required
          bind:value={code}
        />
      {:else if enrolled}
        <p>
          Save these codes. Each one works once if you lose your phone, and they are not shown
          again.
        </p>
        <ul class="grid gap-1 rounded-control border bg-background p-3 font-mono text-xs/4 sm:grid-cols-2">
          {#each enrolled.recovery_codes as item (item)}<li>{item}</li>{/each}
        </ul>
        <Button variant="outline" onclick={save}>Download</Button>
        <label class="flex items-center gap-2">
          <input type="checkbox" required bind:checked={saved} />
          I have saved them
        </label>
      {/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex items-center justify-between gap-4">
        {#if step === 0 && session.state !== 'setup'}
          <a href="/" class="link" onclick={router.follow}>Back</a>
        {/if}
        <Button type="submit" class="ml-auto" disabled={busy || (step === 3 && !saved)}>
          {step === 3 ? 'Open the panel' : 'Next'}
        </Button>
      </div>
    </form>
  </Card>
</main>

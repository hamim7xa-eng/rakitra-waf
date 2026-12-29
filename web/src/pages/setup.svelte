<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W01, also for people who were invited or whose account was reset. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AuthField from '$lib/components/auth-field.svelte';
  import AuthLayout from '$lib/components/auth-layout.svelte';
  import AuthSubmit from '$lib/components/auth-submit.svelte';
  import CopyButton from '$lib/components/copy-button.svelte';
  import Qr from '$lib/components/qr.svelte';
  import SetupSteps from '$lib/components/setup-steps.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { download } from '$lib/format';
  import { router } from '$lib/router.svelte';
  import { roleNames, session } from '$lib/session.svelte';
  import Check from '@lucide/svelte/icons/check';
  import Download from '@lucide/svelte/icons/download';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import Lock from '@lucide/svelte/icons/lock';
  import Mail from '@lucide/svelte/icons/mail';
  import Smartphone from '@lucide/svelte/icons/smartphone';
  import User from '@lucide/svelte/icons/user';

  const command = 'sudo rakitra-waf init --web';
  /** Whether this is the first account of the server. */
  const first = $derived(session.state === 'setup');

  let step = $state(0);
  let token = $state('');
  let invitation = $state.raw<Schemas['Invitation']>();
  let name = $state('');
  let email = $state('');
  let password = $state('');
  let repeated = $state('');
  let shown = $state(false);
  let authenticator = $state.raw<Schemas['Authenticator']>();
  let code = $state('');
  let enrolled = $state.raw<Schemas['Enrolled']>();
  let saved = $state(false);
  let error = $state('');
  let busy = $state(false);

  const steps = $derived([
    {
      title: first ? 'Setup token' : 'Invitation token',
      text: first ? 'Shows that this server is yours.' : 'Shows that the invitation is yours.',
    },
    { title: 'Your details', text: 'Your name, email, and a strong password.' },
    { title: 'Authenticator app', text: 'A second lock, on your phone.' },
    { title: 'Recovery codes', text: 'Your way back in if you lose that phone.' },
  ]);
  const screens = $derived([
    {
      title: 'Start with your token',
      text: first
        ? 'Run this command on the server. It prints a token that works once.'
        : 'Paste the token you got from your admin. It works once.',
      action: 'Continue',
      busy: 'Checking…',
    },
    {
      title: 'Tell us who you are',
      text: `This account will have the ${roleNames[invitation?.role ?? ''] ?? invitation?.role} role.`,
      action: 'Continue',
      busy: 'Saving…',
    },
    {
      title: 'Connect your phone',
      text: 'You will need a code from it each time you sign in.',
      action: 'Create account',
      busy: 'Creating account…',
    },
    {
      title: 'Save your recovery codes',
      text: 'Each code works once in place of your phone. You will not see them again.',
      action: 'Open the panel',
      busy: 'Opening…',
    },
  ]);
  const screen = $derived(screens[step]!);

  // The server checks these too, and also refuses passwords close to the name or email.
  const rules = $derived([
    { text: '12 characters or more', met: [...password].length >= 12 },
    { text: '6 different characters or more', met: new Set(password.toLowerCase()).size >= 6 },
    { text: 'Both passwords match', met: password !== '' && password === repeated },
  ]);

  const focus = (field: HTMLElement) => field.focus();
  const codes = $derived(enrolled?.recovery_codes.join('\n') ?? '');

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
        token = token.trim();
        invitation = await ask(api.POST('/api/v1/auth/invitation', { body: { token } }));
        name ||= invitation.name ?? '';
        email = invitation.email ?? email;
      } else if (step === 1) {
        const body = { token, name, email, password };
        authenticator = await ask(api.POST('/api/v1/auth/enroll', { body }));
        password = repeated = '';
        shown = false;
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

  function back() {
    error = code = '';
    step -= 1;
  }

  const save = () =>
    download(
      'rakitra-waf-recovery-codes.txt',
      `Rakitra WAF recovery codes for ${enrolled?.email}\n\n${codes}\n`,
      'text/plain',
    );

  /** The codes are gone after a reload, so the browser asks first. */
  function leaving(event: BeforeUnloadEvent) {
    if (enrolled && !saved) event.preventDefault();
  }
</script>

<svelte:head><title>Set up your account · Rakitra WAF</title></svelte:head>
<svelte:window onbeforeunload={leaving} />

{#snippet aside()}
  <div class="rise px-10">
    <p class="text-[40px]/[48px] font-semibold tracking-tight">
      {#if first}Your firewall is ready.<br />Now make it yours.{:else}Good to have you<br />on the team.{/if}
    </p>
    <p class="mt-4 mb-10 max-w-[440px] text-base/6 text-muted-foreground">
      Four short steps to an account that a stolen password alone cannot open.
    </p>
    <SetupSteps {steps} current={step} />
  </div>
  <p class="flex items-center gap-3 px-10 text-muted-foreground">
    <Smartphone class="size-5 shrink-0 text-brand" aria-hidden="true" />
    Keep your phone nearby. You will need an authenticator app.
  </p>
{/snippet}

{#snippet progress()}
  <p class="mt-8 text-xs/4 font-semibold text-muted-foreground">
    Step {step + 1} of {steps.length} · {steps[step]!.title}
  </p>
  <div class="mt-3 flex gap-2" aria-hidden="true">
    {#each steps as { title }, index (title)}
      <span
        class={[
          'h-1 flex-1 rounded-full transition-colors duration-500',
          index <= step ? 'bg-primary' : 'bg-border',
        ]}
      ></span>
    {/each}
  </div>
{/snippet}

<AuthLayout title={screen.title} text={screen.text} {aside} {progress} onsubmit={next}>
  {#key step}
    <div class="rise space-y-5">
      {#if step === 0}
        {#if first}
          <div class="flex items-center gap-2 rounded-card border bg-background p-2 pl-4 lg:bg-card">
            <code class="min-w-0 flex-1 font-mono text-xs/4 break-words">{command}</code>
            <CopyButton text={command} label="Copy" />
          </div>
        {/if}
        <AuthField
          label={steps[0]!.title}
          icon={KeyRound}
          class="font-mono"
          placeholder="Paste it here"
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          required
          {@attach focus}
          bind:value={token}
        />
      {:else if step === 1}
        <AuthField
          label="Name"
          icon={User}
          autocomplete="name"
          required
          {@attach focus}
          bind:value={name}
        />
        <AuthField
          label="Email"
          hint={invitation?.email ? 'Set by your admin.' : undefined}
          icon={Mail}
          type="email"
          autocomplete="username"
          required
          readonly={Boolean(invitation?.email)}
          bind:value={email}
        />
        <AuthField
          label="Password"
          hint="A few random words are strong and easy to remember."
          icon={Lock}
          type="password"
          autocomplete="new-password"
          minlength={12}
          required
          bind:shown
          bind:value={password}
        />
        <AuthField
          label="Repeat password"
          icon={Lock}
          type="password"
          autocomplete="new-password"
          required
          bind:shown
          bind:value={repeated}
        />
        <ul class="space-y-2">
          {#each rules as { text, met } (text)}
            <li
              class={[
                'flex items-center gap-2 transition-colors',
                met ? 'text-success' : 'text-muted-foreground',
              ]}
            >
              <span
                class={[
                  'grid size-4 place-items-center rounded-full border transition-colors',
                  met && 'border-success',
                ]}
              >
                {#if met}<Check class="size-3" aria-hidden="true" />{/if}
              </span>
              {text}
              {#if met}<span class="sr-only">(done)</span>{/if}
            </li>
          {/each}
        </ul>
      {:else if step === 2 && authenticator}
        <div class="flex flex-col gap-5 sm:flex-row sm:items-center">
          <Qr rows={authenticator.qr} class="size-44 shrink-0 self-center rounded-card border" />
          <ol class="list-decimal space-y-3 pl-4 marker:font-semibold marker:text-brand">
            <li>Open your authenticator app and add an account.</li>
            <li>Scan this QR code.</li>
            <li>Type the 6 digits it shows below.</li>
          </ol>
        </div>
        <a
          href={authenticator.uri}
          class="flex min-h-12 items-center justify-center gap-2 rounded-control border font-semibold sm:hidden"
        >
          <Smartphone class="size-4" aria-hidden="true" /> Open in my authenticator app
        </a>
        <details class="rounded-card border px-4 py-3">
          <summary class="cursor-pointer font-semibold">Cannot scan it?</summary>
          <p class="mt-3 text-muted-foreground">Type this key into the app instead:</p>
          <div class="mt-2 flex items-center gap-3">
            <span class="min-w-0 flex-1 font-mono text-xs/4 break-all select-all">{authenticator.secret}</span>
            <CopyButton text={authenticator.secret} label="Copy key" />
          </div>
        </details>
        <AuthField
          label="6-digit code"
          icon={KeyRound}
          class="font-mono tracking-[0.3em]"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength={7}
          required
          {@attach focus}
          bind:value={code}
        />
      {:else if enrolled}
        <div class="overflow-hidden rounded-card border bg-card">
          <ul class="grid gap-x-4 gap-y-3 p-4 font-mono text-xs/4 min-[400px]:grid-cols-2">
            {#each enrolled.recovery_codes as item (item)}<li class="select-all">{item}</li>{/each}
          </ul>
          <div class="grid grid-cols-2 gap-2 border-t p-2">
            <CopyButton text={codes} label="Copy all" />
            <Button variant="outline" onclick={save}>
              <Download class="size-4" aria-hidden="true" /> Download
            </Button>
          </div>
        </div>
        <p class="text-muted-foreground">
          A password manager is a good place for them. Keep them away from your phone.
        </p>
        <label
          class={[
            'flex min-h-12 cursor-pointer items-center gap-3 rounded-card border px-4 font-semibold transition-colors',
            saved && 'border-success',
          ]}
        >
          <input type="checkbox" class="size-4 accent-primary" required bind:checked={saved} />
          I have saved them
        </label>
      {/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
    </div>
  {/key}

  <AuthSubmit label={screen.action} busyLabel={screen.busy} {busy} disabled={step === 3 && !saved} />

  {#if step === 0 && !first}
    <div class="mt-8 flex flex-wrap justify-between gap-x-4 gap-y-2 border-t pt-6">
      <span class="text-muted-foreground">Already have an account?</span>
      <a href="/" class="link" onclick={router.follow}>Sign in</a>
    </div>
  {:else if step === 1 || step === 2}
    <Button variant="ghost" class="mt-2 h-12 w-full" disabled={busy} onclick={back}>Back</Button>
  {/if}
</AuthLayout>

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
  import { t } from '$lib/i18n';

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
      title: first ? t('Setup token') : t('Invitation token'),
      text: first ? t('Shows that this server is yours.') : t('Shows that the invitation is yours.'),
    },
    { title: t('Your details'), text: t('Your name, email, and a strong password.') },
    { title: t('Authenticator app'), text: t('A second lock, on your phone.') },
    { title: t('Recovery codes'), text: t('Your way back in if you lose that phone.') },
  ]);
  const screens = $derived([
    {
      title: t('Start with your token'),
      text: first
        ? t('Run this command on the server. It prints a token that works once.')
        : t('Paste the token you got from your admin. It works once.'),
      action: t('Continue'),
      busy: t('Checking…'),
    },
    {
      title: t('Tell us who you are'),
      text: t('This account will have the {role} role.', { role: roleNames[invitation?.role ?? ''] ?? invitation?.role }),
      action: t('Continue'),
      busy: t('Saving…'),
    },
    {
      title: t('Connect your phone'),
      text: t('You will need a code from it each time you sign in.'),
      action: t('Create account'),
      busy: t('Creating account…'),
    },
    {
      title: t('Save your recovery codes'),
      text: t('Each code works once in place of your phone. You will not see them again.'),
      action: t('Open the panel'),
      busy: t('Opening…'),
    },
  ]);
  const screen = $derived(screens[step]!);

  // The server checks these too, and also refuses passwords close to the name or email.
  const rules = $derived([
    { text: t('12 characters or more'), met: [...password].length >= 12 },
    { text: t('6 different characters or more'), met: new Set(password.toLowerCase()).size >= 6 },
    { text: t('Both passwords match'), met: password !== '' && password === repeated },
  ]);

  const focus = (field: HTMLElement) => field.focus();
  const codes = $derived(enrolled?.recovery_codes.join('\n') ?? '');

  async function next(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    if (step === 1 && password !== repeated) {
      error = t('The two passwords do not match.');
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
      `${t('Rakitra WAF recovery codes for {email}', { email: enrolled?.email })}\n\n${codes}\n`,
      'text/plain',
    );

  /** The codes are gone after a reload, so the browser asks first. */
  function leaving(event: BeforeUnloadEvent) {
    if (enrolled && !saved) event.preventDefault();
  }
</script>

<svelte:head><title>{t('Set up your account · Rakitra WAF')}</title></svelte:head>
<svelte:window onbeforeunload={leaving} />

{#snippet aside()}
  <div class="rise px-10">
    <p class="text-[40px]/[48px] font-semibold tracking-tight">
      {first ? t('Your firewall is ready. Now make it yours.') : t('Good to have you on the team.')}
    </p>
    <p class="mt-4 mb-10 max-w-[440px] text-base/6 text-muted-foreground">
      {t('Four short steps to an account that a stolen password alone cannot open.')}
    </p>
    <SetupSteps {steps} current={step} />
  </div>
  <p class="flex items-center gap-3 px-10 text-muted-foreground">
    <Smartphone class="size-5 shrink-0 text-brand" aria-hidden="true" />
    {t('Keep your phone nearby. You will need an authenticator app.')}
  </p>
{/snippet}

{#snippet progress()}
  <p class="mt-8 text-xs/4 font-semibold text-muted-foreground">
    {t('Step {value} of {count} · {title}', { value: step + 1, count: steps.length, title: steps[step]!.title })}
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
            <CopyButton text={command} label={t('Copy')} />
          </div>
        {/if}
        <AuthField
          label={steps[0]!.title}
          icon={KeyRound}
          class="font-mono"
          placeholder={t('Paste it here')}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          required
          {@attach focus}
          bind:value={token}
        />
      {:else if step === 1}
        <AuthField
          label={t('Name')}
          icon={User}
          autocomplete="name"
          required
          {@attach focus}
          bind:value={name}
        />
        <AuthField
          label={t('Email')}
          hint={invitation?.email ? t('Set by your admin.') : undefined}
          icon={Mail}
          type="email"
          autocomplete="username"
          required
          readonly={Boolean(invitation?.email)}
          bind:value={email}
        />
        <AuthField
          label={t('Password')}
          hint={t('A few random words are strong and easy to remember.')}
          icon={Lock}
          type="password"
          autocomplete="new-password"
          minlength={12}
          required
          bind:shown
          bind:value={password}
        />
        <AuthField
          label={t('Repeat password')}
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
              {#if met}<span class="sr-only">{t('(done)')}</span>{/if}
            </li>
          {/each}
        </ul>
      {:else if step === 2 && authenticator}
        <div class="flex flex-col gap-5 sm:flex-row sm:items-center">
          <Qr rows={authenticator.qr} class="size-44 shrink-0 self-center rounded-card border" />
          <ol class="list-decimal space-y-3 pl-4 marker:font-semibold marker:text-brand">
            <li>{t('Open your authenticator app and add an account.')}</li>
            <li>{t('Scan this QR code.')}</li>
            <li>{t('Type the 6 digits it shows below.')}</li>
          </ol>
        </div>
        <a
          href={authenticator.uri}
          class="flex min-h-12 items-center justify-center gap-2 rounded-control border font-semibold sm:hidden"
        >
          <Smartphone class="size-4" aria-hidden="true" /> {t('Open in my authenticator app')}
        </a>
        <details class="rounded-card border px-4 py-3">
          <summary class="cursor-pointer font-semibold">{t('Cannot scan it?')}</summary>
          <p class="mt-3 text-muted-foreground">{t('Type this key into the app instead:')}</p>
          <div class="mt-2 flex items-center gap-3">
            <span class="min-w-0 flex-1 font-mono text-xs/4 break-all select-all">{authenticator.secret}</span>
            <CopyButton text={authenticator.secret} label={t('Copy key')} />
          </div>
        </details>
        <AuthField
          label={t('6-digit code')}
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
            <CopyButton text={codes} label={t('Copy all')} />
            <Button variant="outline" onclick={save}>
              <Download class="size-4" aria-hidden="true" /> {t('Download')}
            </Button>
          </div>
        </div>
        <p class="text-muted-foreground">
          {t('A password manager is a good place for them. Keep them away from your phone.')}
        </p>
        <label
          class={[
            'flex min-h-12 cursor-pointer items-center gap-3 rounded-card border px-4 font-semibold transition-colors',
            saved && 'border-success',
          ]}
        >
          <input type="checkbox" class="size-4 accent-primary" required bind:checked={saved} />
          {t('I have saved them')}
        </label>
      {/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
    </div>
  {/key}

  <AuthSubmit label={screen.action} busyLabel={screen.busy} {busy} disabled={step === 3 && !saved} />

  {#if step === 0 && !first}
    <div class="mt-8 flex flex-wrap justify-between gap-x-4 gap-y-2 border-t pt-6">
      <span class="text-muted-foreground">{t('Already have an account?')}</span>
      <a href="/" class="link" onclick={router.follow}>{t('Sign in')}</a>
    </div>
  {:else if step === 1 || step === 2}
    <Button variant="ghost" class="mt-2 h-12 w-full" disabled={busy} onclick={back}>{t('Back')}</Button>
  {/if}
</AuthLayout>

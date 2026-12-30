<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W02 -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import AuthField from '$lib/components/auth-field.svelte';
  import AuthLayout from '$lib/components/auth-layout.svelte';
  import AuthSubmit from '$lib/components/auth-submit.svelte';
  import LoginTraffic from '$lib/components/login-traffic.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import FlaskConical from '@lucide/svelte/icons/flask-conical';
  import History from '@lucide/svelte/icons/history';
  import Lock from '@lucide/svelte/icons/lock';
  import Mail from '@lucide/svelte/icons/mail';
  import SearchCheck from '@lucide/svelte/icons/search-check';
  import { t } from '$lib/i18n';

  let email = $state('');
  let password = $state('');
  let shown = $state(false);
  let ticket = $state('');
  let code = $state('');
  let recovery = $state(false);
  let error = $state('');
  let busy = $state(false);

  const focus = (field: HTMLElement) => field.focus();

  const features = [
    { icon: SearchCheck, title: t('Clear reasons'), text: t('See which rule stopped a request, and why.') },
    { icon: FlaskConical, title: t('Safe to try'), text: t('Watch in detect mode before you block.') },
    { icon: History, title: t('On the record'), text: t('Every change and sign-in is logged.') },
  ];
  const text = $derived(
    !ticket
      ? t('Sign in to see what was blocked and what needs your attention.')
      : recovery
        ? t('Enter one of the recovery codes you saved.')
        : t('Enter the code from your authenticator app.'),
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      if (!ticket) {
        const body = { email, password };
        ticket = (await ask(api.POST('/api/v1/auth/login', { body }))).ticket;
        password = '';
        shown = false;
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

<svelte:head><title>{t('Sign in · Rakitra WAF')}</title></svelte:head>

{#snippet aside()}
  <div>
    <div class="rise max-w-[600px] space-y-4 px-10">
      <p class="text-[40px]/[48px] font-semibold tracking-tight text-balance">
        {t('Good traffic in. Attacks out.')}
      </p>
      <p class="max-w-[440px] text-base/6 text-muted-foreground">
        {t('Rakitra WAF checks every request before it reaches your app, and shows you what it stopped.')}
      </p>
    </div>
    <div class="mt-8"><LoginTraffic /></div>
  </div>
  <ul class="grid grid-cols-3 gap-6 px-10">
    {#each features as feature (feature.title)}
      <li>
        <feature.icon class="size-5 text-brand" aria-hidden="true" />
        <p class="mt-3 font-semibold">{feature.title}</p>
        <p class="mt-1 text-xs/4 text-muted-foreground [@media(max-height:760px)]:hidden">
          {feature.text}
        </p>
      </li>
    {/each}
  </ul>
{/snippet}

<AuthLayout title={ticket ? t('One more step') : t('Welcome back')} {text} {aside} onsubmit={submit}>
  <div class="space-y-5">
    {#if session.ended && !error && !ticket}
      <Notice kind="warning">{t('Your session expired. Sign in again.')}</Notice>
    {/if}
    {#if !ticket}
      <AuthField
        label={t('Work email')}
        icon={Mail}
        type="email"
        autocomplete="username"
        placeholder="you@company.com"
        required
        bind:value={email}
      />
      <AuthField
        label={t('Password')}
        icon={Lock}
        type="password"
        autocomplete="current-password"
        placeholder={t('Enter your password')}
        required
        bind:shown
        bind:value={password}
      />
    {:else}
      {#key recovery}
        <Field
          label={recovery ? t('Recovery code') : t('6-digit code')}
          class="rise space-y-2 [&_input]:h-12 [&_input]:text-base lg:[&_input]:text-sm"
          inputmode={recovery ? 'text' : 'numeric'}
          autocomplete="one-time-code"
          {@attach focus}
          required
          bind:value={code}
        />
      {/key}
    {/if}
    {#if error}<Notice kind="danger">{error}</Notice>{/if}
  </div>

  <AuthSubmit
    label={ticket ? t('Verify') : t('Sign in')}
    busyLabel={ticket ? t('Checking…') : t('Signing in…')}
    {busy}
  />

  <div class="mt-8 flex flex-wrap justify-between gap-x-4 gap-y-2 border-t pt-6">
    {#if ticket}
      <button type="button" class="link" onclick={() => (recovery = !recovery)}>
        {recovery ? t('Use an authenticator code') : t('Lost your phone? Use a recovery code')}
      </button>
      <button type="button" class="link" onclick={restart}>{t('Start over')}</button>
    {:else}
      <span class="text-muted-foreground">{t('Invited to the team?')}</span>
      <a href="/setup" class="link" onclick={router.follow}>{t('Set up your account')}</a>
    {/if}
  </div>
</AuthLayout>

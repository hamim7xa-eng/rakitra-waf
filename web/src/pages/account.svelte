<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import KeyRound from '@lucide/svelte/icons/key-round';
  import LifeBuoy from '@lucide/svelte/icons/life-buoy';
  import { api, ask, message } from '$lib/api/client';
  import Avatar from '$lib/components/avatar.svelte';
  import NewSecret from '$lib/components/new-secret.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { isRole, roles } from '$lib/roles';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  let current = $state('');
  let password = $state('');
  let ok = $state(false);
  let error = $state('');
  let done = $state('');
  let busy = $state(false);
  const me = $derived(session.me);
  const role = $derived(isRole(me?.role) ? roles[me.role] : undefined);
  const codes = $derived(me?.recovery_codes ?? 0);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    busy = true;
    try {
      const body = { current, password };
      done = said((await ask(api.POST('/api/v1/auth/password', { body }))).message);
      current = password = '';
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Title text={t('My account')} about={t('How you sign in, and what you may do here.')} />
<div class="space-y-4">
  <Card>
    <div class="flex flex-wrap items-center gap-4">
      <Avatar name={me?.name ?? ''} />
      <div class="min-w-0 flex-1 basis-56">
        <h2 class="text-base/6 font-semibold wrap-anywhere">{me?.name}</h2>
        <p class="text-muted-foreground">
          <strong class="text-foreground">{role?.title ?? me?.role}</strong>{role ? `. ${role.text}` : ''}
        </p>
        {#if me?.apps.length}
          <p class="text-muted-foreground wrap-anywhere">{t('Only for {value}.', { value: me.apps.join(', ') })}</p>
        {/if}
      </div>
    </div>
  </Card>
  <Section
    icon={LifeBuoy}
    title={t('Recovery codes')}
    about={t('Did you lose the phone with your authenticator app? Each code lets you sign in once without it. You saved them when you made your account.')}
  >
    <p class={['text-base/6 font-semibold', codes < 3 ? 'text-warning' : '']}>
      {n(codes, '1 code left', '{count} codes left')}
    </p>
    {#if codes < 3}
      <Notice kind="warning">
        {codes ? t('Your codes are almost used up.') : t('You have no codes left.')}
        {t('Ask another admin to reset your sign-in. You then choose a new password and get new codes.')}
      </Notice>
    {/if}
  </Section>
  <form onsubmit={submit}>
    <!-- Tells password managers which account it is. -->
    <input type="text" autocomplete="username" value={me?.name} readonly hidden />
    <Section
      icon={KeyRound}
      title={t('Password')}
      about={t('After a change you stay signed in here, and are signed out everywhere else.')}
    >
      <Field
        label={t('Current password')}
        type="password"
        autocomplete="current-password"
        required
        class="max-w-md"
        bind:value={current}
      />
      <NewSecret
        kind="password"
        hint={t('A few random words are strong and easy to remember.')}
        bind:value={password}
        bind:ok
      />
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      <Button type="submit" disabled={busy || !current || !ok}>
        {busy ? t('Changing…') : t('Change password')}
      </Button>
    </Section>
  </form>
</div>

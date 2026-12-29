<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import BellRing from '@lucide/svelte/icons/bell-ring';
  import MessageCircle from '@lucide/svelte/icons/message-circle';
  import SendIcon from '@lucide/svelte/icons/send';
  import Webhook from '@lucide/svelte/icons/webhook';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import IntegrationTest from '$lib/components/integration-test.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Count from '$lib/components/ui/count.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import { formatAway } from '$lib/format';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { notifications: Schemas['Notifications']; refresh: () => Promise<void> };
  let { notifications, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => notifications);
  let on = $state({
    telegram: Boolean(start.telegram),
    discord: Boolean(start.discord),
    webhook: Boolean(start.webhook),
  });
  let chat = $state(start.telegram?.chat_id ?? '');
  let secrets = $state({ telegram: '', discord: '', webhook: '' });
  let when = $state({
    block_spikes: start.block_spikes,
    upstreams: start.upstreams,
    certificates: start.certificates,
    every_block: start.every_block,
  });
  let pause = $state(start.pause_minutes);
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');

  const moments = [
    {
      key: 'block_spikes',
      label: t('An attack seems to be going on'),
      hint: t('At least 50 blocked requests in a minute, and 5 times more than usual.'),
    },
    {
      key: 'upstreams',
      label: t('An application stops answering'),
      hint: t('And again when it is back.'),
    },
    {
      key: 'certificates',
      label: t('A certificate needs attention'),
      hint: t('It ends within 14 days, or a new one could not be requested.'),
    },
    {
      key: 'every_block',
      label: t('Every blocked request'),
      hint: t('This can be a lot. The messages contain the IP of the visitor.'),
    },
  ] as const;
  const places = [
    {
      key: 'discord',
      icon: MessageCircle,
      label: 'Discord',
      about: t('A message in a channel of your Discord server.'),
      field: t('Webhook address'),
      hint: t('In Discord, open Server Settings, Integrations, Webhooks, and copy the address of a webhook.'),
    },
    {
      key: 'webhook',
      icon: Webhook,
      label: t('Another program'),
      about: t('For your own script or another tool (webhook). It gets every message as JSON.'),
      field: t('Address'),
      hint: t('It must accept JSON over POST.'),
    },
  ] as const;
  const nowhere = $derived(!on.telegram && !on.discord && !on.webhook);

  const send: Send = (step) => {
    const channel = (name: 'discord' | 'webhook') =>
      on[name] ? { url: secrets[name] || null } : null;
    const body = {
      telegram: on.telegram ? { chat_id: chat, token: secrets.telegram || null } : null,
      discord: channel('discord'),
      webhook: channel('webhook'),
      ...when,
      pause_minutes: Number(pause),
      ...step,
    };
    return ask(api.POST('/api/v1/integrations/notifications', { body }));
  };

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    }
  }

  async function saved(text: string) {
    done = text;
    secrets = { telegram: '', discord: '', webhook: '' };
    await refresh();
  }
</script>

{#snippet status(name: string, label: string, status: Schemas['ChannelStatus'], server?: string | null)}
  <div class="flex flex-wrap items-center gap-x-4 gap-y-2 border-t pt-4">
    <p class="min-w-0 flex-1 basis-56 wrap-anywhere">
      {#if status.error}
        <span class="text-danger">{t('✕ The last message did not arrive: {error}', { error: said(status.error) })}</span>
      {:else if status.last_sent}
        <span class="text-success">{t('✓ Works.')}</span>
          {t('Last message {time}', { time: formatAway(status.last_sent) })}
      {:else}
        <span class="text-muted-foreground">
          {t('Nothing was sent since this server started. Try it with a test message.')}
        </span>
      {/if}
      {#if server}<span class="block text-muted-foreground">{t('Sends to {server}', { server })}</span>{/if}
    </p>
    <div><IntegrationTest target={name} {label} {refresh} /></div>
  </div>
{/snippet}

<form onsubmit={save} class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <h2 class="text-section-title font-semibold">{t('Where should messages go?')}</h2>
  <Section icon={SendIcon} title="Telegram" about={t('A message in a chat, a group, or a channel.')}>
    {#snippet action()}<Switch label="Telegram" bare bind:checked={on.telegram} />{/snippet}
    {#if on.telegram}
      <ol class="list-decimal space-y-1 pl-5 text-muted-foreground">
        <li>{t('In Telegram, send /newbot to @BotFather. It gives you a token.')}</li>
        <li>{t('Add the new bot to your group or channel, or send it a message yourself.')}</li>
        <li>{t('Fill in both fields here, save, and send a test message.')}</li>
      </ol>
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label={t('Bot token')}
          type="password"
          autocomplete="off"
          hint={t('It is stored on the server, and never shown again.')}
          placeholder={notifications.telegram ? t('Keep the current one') : ''}
          required={!notifications.telegram}
          bind:value={secrets.telegram}
        />
        <Field
          label={t('Chat')}
          hint={t('The number of the chat, or the @name of a channel.')}
          placeholder="-1001234567890"
          required
          bind:value={chat}
        />
      </div>
      {#if notifications.telegram}
        {@render status('telegram', 'Telegram', notifications.telegram.status)}
      {/if}
    {/if}
  </Section>
  {#each places as { key, icon, label, about, field, hint } (key)}
    <Section {icon} title={label} {about}>
      {#snippet action()}<Switch {label} bare bind:checked={on[key]} />{/snippet}
      {#if on[key]}
        <Field
          label={key === 'discord' ? field : t('Address of the program')}
          type="password"
          autocomplete="off"
          hint={`${hint} ${t('It is a secret, so it is never shown again.')}`}
          placeholder={notifications[key] ? t('Keep the current one') : 'https://'}
          required={!notifications[key]}
          bind:value={secrets[key]}
        />
        {const present = $derived(notifications[key])}
        {#if present}{@render status(key, label, present.status, present.server)}{/if}
      {/if}
    </Section>
  {/each}
  <Section
    icon={BellRing}
    title={t('When do you want a message?')}
    about={t('These are also shown by the bell at the top of the panel.')}
  >
    {#if nowhere}
      <p class="text-muted-foreground">
        {t('Turn on a place above first. Until then, no messages are sent.')}
      </p>
    {/if}
    <div class="divide-y">
      {#each moments as { key, label, hint } (key)}
        <div class="py-4 first:pt-0 last:pb-0">
          <Switch {label} {hint} bind:checked={when[key]} />
        </div>
      {/each}
    </div>
    <div class="border-t pt-5">
      <Count
        label={t('Wait between messages about the same thing')}
        unit={t('minutes')}
        max={1440}
        hint={t('So that one problem does not fill your phone.')}
        bind:value={pause}
      />
    </div>
  </Section>
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  <div class="flex justify-end"><Button type="submit">{t('Review and save notifications')}</Button></div>
</form>

{#if plan}
  <Review title={t('Notifications')} {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

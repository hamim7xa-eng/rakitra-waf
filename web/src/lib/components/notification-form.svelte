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
      label: 'An attack seems to be going on',
      hint: 'At least 50 blocked requests in a minute, and 5 times more than usual.',
    },
    {
      key: 'upstreams',
      label: 'An application stops answering',
      hint: 'And again when it is back.',
    },
    {
      key: 'certificates',
      label: 'A certificate needs attention',
      hint: 'It ends within 14 days, or a new one could not be requested.',
    },
    {
      key: 'every_block',
      label: 'Every blocked request',
      hint: 'This can be a lot. The messages contain the IP of the visitor.',
    },
  ] as const;
  const places = [
    {
      key: 'discord',
      icon: MessageCircle,
      label: 'Discord',
      about: 'A message in a channel of your Discord server.',
      field: 'Webhook address',
      hint: 'In Discord, open Server Settings, Integrations, Webhooks, and copy the address of a webhook.',
    },
    {
      key: 'webhook',
      icon: Webhook,
      label: 'Another program',
      about: 'For your own script or another tool (webhook). It gets every message as JSON.',
      field: 'Address',
      hint: 'It must accept JSON over POST.',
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
        <span class="text-danger">✕ The last message did not arrive: {status.error}</span>
      {:else if status.last_sent}
        <span class="text-success">✓ Works.</span> Last message {formatAway(status.last_sent)}
      {:else}
        <span class="text-muted-foreground">
          Nothing was sent since this server started. Try it with a test message.
        </span>
      {/if}
      {#if server}<span class="block text-muted-foreground">Sends to {server}</span>{/if}
    </p>
    <div><IntegrationTest target={name} {label} {refresh} /></div>
  </div>
{/snippet}

<form onsubmit={save} class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <h2 class="text-section-title font-semibold">Where should messages go?</h2>
  <Section icon={SendIcon} title="Telegram" about="A message in a chat, a group, or a channel.">
    {#snippet action()}<Switch label="Telegram" bare bind:checked={on.telegram} />{/snippet}
    {#if on.telegram}
      <ol class="list-decimal space-y-1 pl-5 text-muted-foreground">
        <li>In Telegram, send /newbot to @BotFather. It gives you a token.</li>
        <li>Add the new bot to your group or channel, or send it a message yourself.</li>
        <li>Fill in both fields here, save, and send a test message.</li>
      </ol>
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label="Bot token"
          type="password"
          autocomplete="off"
          hint="It is stored on the server, and never shown again."
          placeholder={notifications.telegram ? 'Keep the current one' : ''}
          required={!notifications.telegram}
          bind:value={secrets.telegram}
        />
        <Field
          label="Chat"
          hint="The number of the chat, or the @name of a channel."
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
          label={key === 'discord' ? field : `${field} of the program`}
          type="password"
          autocomplete="off"
          hint={`${hint} It is a secret, so it is never shown again.`}
          placeholder={notifications[key] ? 'Keep the current one' : 'https://'}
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
    title="When do you want a message?"
    about="These are also shown by the bell at the top of the panel."
  >
    {#if nowhere}
      <p class="text-muted-foreground">
        Turn on a place above first. Until then, no messages are sent.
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
        label="Wait between messages about the same thing"
        unit="minutes"
        max={1440}
        hint="So that one problem does not fill your phone."
        bind:value={pause}
      />
    </div>
  </Section>
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  <div class="flex justify-end"><Button type="submit">Review and save notifications</Button></div>
</form>

{#if plan}
  <Review title="Notifications" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

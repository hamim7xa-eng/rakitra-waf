<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import IntegrationTest from '$lib/components/integration-test.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatTime } from '$lib/format';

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
      label: 'Block spike',
      hint: 'At least 50 in 1 minute, and 5 times more than usual.',
    },
    { key: 'upstreams', label: 'Upstream down', hint: 'And when that upstream recovers.' },
    {
      key: 'certificates',
      label: 'Certificate',
      hint: 'Expires within 14 days, or could not be issued.',
    },
    {
      key: 'every_block',
      label: 'Every block',
      hint: 'Grouped during the pause. Includes visitor IP addresses.',
    },
  ] as const;
  const places = [
    {
      key: 'discord',
      label: 'Discord',
      hint: 'In Discord: Server Settings › Integrations › Webhooks.',
    },
    { key: 'webhook', label: 'Webhook', hint: 'A URL that accepts JSON over POST.' },
  ] as const;

  const send: Send = (step) => {
    const channel = (name: 'discord' | 'webhook') =>
      on[name] ? { url: secrets[name] || null } : null;
    const body = {
      telegram: on.telegram ? { chat_id: chat, token: secrets.telegram || null } : null,
      discord: channel('discord'),
      webhook: channel('webhook'),
      ...when,
      pause_minutes: pause,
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

{#snippet channel(name: 'discord' | 'webhook', label: string, present?: Schemas['Channel'] | null)}
  {#if present}{@render state(name, label, present.status, present.server)}{/if}
{/snippet}

{#snippet state(name: string, label: string, status: Schemas['ChannelStatus'], server?: string | null)}
  <div>
    <p class="mb-2 wrap-anywhere text-muted-foreground">
      {#if server}{server} ·{/if}
      {#if status.error}
        <span class="text-danger">✕ {status.error}</span>
      {:else if status.last_sent}
        ✓ last sent {formatTime(status.last_sent)}
      {:else}
        no messages since the service started
      {/if}
    </p>
    <IntegrationTest target={name} {label} {refresh} />
  </div>
{/snippet}

<Card>
  <form onsubmit={save} class="space-y-6">
    <h2 class="text-section-title font-semibold">Channels</h2>
    {#if done}<Notice kind="success">{done}</Notice>{/if}
    <div class="space-y-3">
      <Check label="Telegram" bind:checked={on.telegram} />
      {#if on.telegram}
        <div class="grid gap-4 sm:grid-cols-2">
          <Field label="Telegram chat" hint="Chat ID, or @channel_name." required bind:value={chat} />
          <Field
            label="Token bot"
            type="password"
            autocomplete="off"
            hint="From @BotFather. Never shown again."
            placeholder={notifications.telegram ? 'Keep the current one' : ''}
            required={!notifications.telegram}
            bind:value={secrets.telegram}
          />
        </div>
        {#if notifications.telegram}
          {@render state('telegram', 'Telegram', notifications.telegram.status)}
        {/if}
      {/if}
    </div>
    {#each places as { key, label, hint } (key)}
      <div class="space-y-3 border-t pt-4">
        <Check {label} bind:checked={on[key]} />
        {#if on[key]}
          <Field
            label={`${label} URL`}
            type="password"
            autocomplete="off"
            hint={`${hint} This URL is secret and is never shown again.`}
            placeholder={notifications[key] ? 'Keep the current one' : 'https://'}
            required={!notifications[key]}
            bind:value={secrets[key]}
          />
          {@render channel(key, label, notifications[key])}
        {/if}
      </div>
    {/each}
    <fieldset class="border-t pt-4">
      <legend class="sr-only">When</legend>
      <h2 class="mb-3 text-section-title font-semibold">When</h2>
      <div class="grid gap-3 sm:grid-cols-2">
        {#each moments as { key, label, hint } (key)}
          <Check {label} {hint} bind:checked={when[key]} />
        {/each}
      </div>
    </fieldset>
    <Field
      label="Pause (minutes)"
      type="number"
      min="1"
      max="1440"
      required
      class="max-w-xs"
      hint="The shortest time between two messages about the same thing."
      bind:value={pause}
    />
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end"><Button type="submit">Save notifications</Button></div>
  </form>
</Card>

{#if plan}
  <Review title="Notifications" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

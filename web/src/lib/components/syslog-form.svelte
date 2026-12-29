<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import ScrollText from '@lucide/svelte/icons/scroll-text';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import IntegrationTest from '$lib/components/integration-test.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import { formatNumber } from '$lib/format';

  type Props = { syslog?: Schemas['Syslog'] | null; refresh: () => Promise<void> };
  let { syslog, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => syslog);
  let enabled = $state(Boolean(start));
  let address = $state(start?.address ?? '');
  let protocol = $state<string>(start?.protocol ?? 'tls');
  let format = $state<string>(start?.format ?? 'json');
  let ca = $state(start?.ca ?? '');
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');

  const send: Send = (step) => {
    const body = {
      enabled,
      address,
      protocol: protocol as Schemas['SyslogProtocol'],
      format: format as Schemas['SyslogFormat'],
      ca: protocol === 'tls' && ca ? ca : null,
      ...step,
    };
    return ask(api.POST('/api/v1/integrations/syslog', { body }));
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
    await refresh();
  }
</script>

<form onsubmit={save} class="space-y-4">
  <h2 class="text-section-title font-semibold">Do you collect logs in one place?</h2>
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <Section
    icon={ScrollText}
    title="Log server (SIEM)"
    about="Sends every event, and who did what in the panel, to a program such as Splunk, Wazuh, or Graylog. Passwords and tokens are masked, but the IPs of visitors are included."
  >
    {#snippet action()}<Switch label="Log server (SIEM)" bare bind:checked={enabled} />{/snippet}
    {#if enabled}
      <Field
        label="Address of the log server"
        hint="The name or IP, a colon, and the port."
        placeholder="siem.example.com:6514"
        required
        class="max-w-md"
        bind:value={address}
      />
      <div>
        <p class="mb-2 font-semibold" aria-hidden="true">Connection</p>
        <div class="w-fit">
          <Choice
            label="Connection"
            options={[
              { value: 'tls', label: 'Encrypted (TLS)' },
              { value: 'tcp', label: 'TCP' },
              { value: 'udp', label: 'UDP' },
            ]}
            bind:value={protocol}
          />
        </div>
        {#if protocol !== 'tls'}
          <p class="mt-2 text-warning">
            ⚠ Not encrypted. Use it only on a private network.
            {#if protocol === 'udp'}Messages can also get lost without a notice.{/if}
          </p>
        {/if}
      </div>
      <div>
        <p class="mb-2 font-semibold" aria-hidden="true">Format</p>
        <div class="w-fit">
          <Choice
            label="Format"
            options={[
              { value: 'json', label: 'JSON' },
              { value: 'cef', label: 'CEF' },
            ]}
            bind:value={format}
          />
        </div>
        <p class="mt-1 text-muted-foreground">
          Most programs read JSON. Choose CEF if yours asks for it, for example ArcSight.
        </p>
      </div>
      {#if protocol === 'tls'}
        <Field
          label="Your own certificate authority (optional)"
          hint="Path of a PEM file on this server. Leave it empty if the certificate comes from a public authority."
          placeholder="/etc/rakitra-waf/siem-ca.pem"
          class="max-w-md"
          bind:value={ca}
        />
      {/if}
    {/if}
    {#if syslog}
      {const { status } = $derived(syslog)}
      <div class="flex flex-wrap items-center gap-x-4 gap-y-2 border-t pt-4">
        <div class="min-w-0 flex-1 basis-56 wrap-anywhere">
          {#if status.error}
            <p class="text-danger">✕ No connection: {status.error}</p>
          {:else if status.connected}
            <p class="text-success">✓ Connected</p>
          {:else}
            <p class="text-muted-foreground">◐ Connecting…</p>
          {/if}
          <p class="text-muted-foreground">
            {formatNumber(status.sent)} sent{status.waiting
              ? `, ${formatNumber(status.waiting)} waiting`
              : ''}
          </p>
          {#if status.dropped}
            <p class="text-warning">
              ⚠ {formatNumber(status.dropped)} were lost, because the log server was away too long.
            </p>
          {/if}
        </div>
        <div><IntegrationTest target="syslog" label="the log server" {refresh} /></div>
      </div>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end"><Button type="submit">Review and save log server</Button></div>
  </Section>
</form>

{#if plan}
  <Review title="Log server" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

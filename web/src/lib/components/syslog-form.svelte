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
  import { formatNumber } from '$lib/format';

  type Props = { syslog?: Schemas['Syslog'] | null; refresh: () => Promise<void> };
  let { syslog, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => syslog);
  let enabled = $state(Boolean(start));
  let address = $state(start?.address ?? '');
  let protocol = $state<Schemas['SyslogProtocol']>(start?.protocol ?? 'tls');
  let format = $state<Schemas['SyslogFormat']>(start?.format ?? 'json');
  let ca = $state(start?.ca ?? '');
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');

  const send: Send = (step) => {
    const body = {
      enabled,
      address,
      protocol,
      format,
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

<Card>
  <form onsubmit={save} class="space-y-4">
    <h2 class="text-section-title font-semibold">SIEM</h2>
    {#if done}<Notice kind="success">{done}</Notice>{/if}
    <Check
      label="Send events and the audit log over syslog"
      hint="Secret values are masked, but visitor IP addresses are included."
      bind:checked={enabled}
    />
    {#if enabled}
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label="Server syslog"
          hint="host:port"
          placeholder="siem.example.com:6514"
          required
          bind:value={address}
        />
        <Field label="Connection">
          {#snippet control(id)}
            <select {id} class="field" bind:value={protocol}>
              <option value="tls">TLS</option>
              <option value="tcp">TCP, not encrypted</option>
              <option value="udp">UDP, not encrypted</option>
            </select>
          {/snippet}
        </Field>
        <Field label="Format">
          {#snippet control(id)}
            <select {id} class="field" bind:value={format}>
              <option value="json">JSON</option>
              <option value="cef">CEF</option>
            </select>
          {/snippet}
        </Field>
        {#if protocol === 'tls'}
          <Field
            label="File CA"
            hint="Path to a PEM file on the WAF server. Leave empty if the SIEM uses a public CA."
            bind:value={ca}
          />
        {/if}
      </div>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    {#if syslog}
      <div class="border-t pt-4">
        <p class="mb-2 wrap-anywhere">
          {#if syslog.status.error}
            <span class="text-danger">✕ {syslog.status.error}</span>
          {:else}
            {syslog.status.connected ? '✓ Connected' : '◐ Connecting'}
          {/if}
          · sent {formatNumber(syslog.status.sent)} · queued {formatNumber(
            syslog.status.waiting,
          )} · dropped {formatNumber(syslog.status.dropped)}
        </p>
        <IntegrationTest target="syslog" label="syslog" {refresh} />
      </div>
    {/if}
    <div class="flex justify-end"><Button type="submit">Save SIEM</Button></div>
  </form>
</Card>

{#if plan}
  <Review title="SIEM" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

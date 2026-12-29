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
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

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
  <h2 class="text-section-title font-semibold">{t('Do you collect logs in one place?')}</h2>
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <Section
    icon={ScrollText}
    title={t('Log server (SIEM)')}
    about={t('Sends every event, and who did what in the panel, to a program such as Splunk, Wazuh, or Graylog. Passwords and tokens are masked, but the IPs of visitors are included.')}
  >
    {#snippet action()}<Switch label={t('Log server (SIEM)')} bare bind:checked={enabled} />{/snippet}
    {#if enabled}
      <Field
        label={t('Address of the log server')}
        hint={t('The name or IP, a colon, and the port.')}
        placeholder="siem.example.com:6514"
        required
        class="max-w-md"
        bind:value={address}
      />
      <div>
        <p class="mb-2 font-semibold" aria-hidden="true">{t('Connection')}</p>
        <div class="w-fit">
          <Choice
            label={t('Connection')}
            options={[
              { value: 'tls', label: t('Encrypted (TLS)') },
              { value: 'tcp', label: 'TCP' },
              { value: 'udp', label: 'UDP' },
            ]}
            bind:value={protocol}
          />
        </div>
        {#if protocol !== 'tls'}
          <p class="mt-2 text-warning">
            {t('⚠ Not encrypted. Use it only on a private network.')}
            {#if protocol === 'udp'}{t('Messages can also get lost without a notice.')}{/if}
          </p>
        {/if}
      </div>
      <div>
        <p class="mb-2 font-semibold" aria-hidden="true">{t('Format')}</p>
        <div class="w-fit">
          <Choice
            label={t('Format')}
            options={[
              { value: 'json', label: 'JSON' },
              { value: 'cef', label: 'CEF' },
            ]}
            bind:value={format}
          />
        </div>
        <p class="mt-1 text-muted-foreground">
          {t('Most programs read JSON. Choose CEF if yours asks for it, for example ArcSight.')}
        </p>
      </div>
      {#if protocol === 'tls'}
        <Field
          label={t('Your own certificate authority (optional)')}
          hint={t('Path of a PEM file on this server. Leave it empty if the certificate comes from a public authority.')}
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
            <p class="text-danger">{t('✕ No connection: {error}', { error: said(status.error) })}</p>
          {:else if status.connected}
            <p class="text-success">{t('✓ Connected')}</p>
          {:else}
            <p class="text-muted-foreground">{t('◐ Connecting…')}</p>
          {/if}
          <p class="text-muted-foreground">
            {status.waiting
              ? t('{sent} sent, {waiting} waiting', { sent: formatNumber(status.sent), waiting: formatNumber(status.waiting) })
              : t('{sent} sent', { sent: formatNumber(status.sent) })}
          </p>
          {#if status.dropped}
            <p class="text-warning">
              {t('⚠ {dropped} were lost, because the log server was away too long.', { dropped: formatNumber(status.dropped) })}
            </p>
          {/if}
        </div>
        <div><IntegrationTest target="syslog" label={t('the log server')} {refresh} /></div>
      </div>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end"><Button type="submit">{t('Review and save log server')}</Button></div>
  </Section>
</form>

{#if plan}
  <Review title={t('Log server')} {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

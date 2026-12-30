<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import ChartLine from '@lucide/svelte/icons/chart-line';
  import FileCode from '@lucide/svelte/icons/file-code';
  import Network from '@lucide/svelte/icons/network';
  import Server from '@lucide/svelte/icons/server';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Once from '$lib/components/once.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Snippet from '$lib/components/snippet.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { metrics?: Schemas['Metrics'] | null; refresh: () => Promise<void> };
  let { metrics, refresh }: Props = $props();
  const LOCAL = '127.0.0.1';
  const split = (address: string): [string, string] => {
    const at = address.lastIndexOf(':');
    return [address.slice(0, at), address.slice(at + 1)];
  };
  // What is typed stays when the state is loaded again.
  const [startHost, startPort] = untrack(() => split(metrics?.listen ?? `${LOCAL}:9100`));
  const isLocal = (host: string) => host.startsWith('127.') || host === '[::1]';
  let enabled = $state(untrack(() => Boolean(metrics)));
  let far = $state(!isLocal(startHost));
  let host = $state(isLocal(startHost) ? '0.0.0.0' : startHost);
  let port = $state(startPort);
  let wanted = $state(untrack(() => Boolean(metrics?.token)));
  let renew = $state(false);
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');
  let created = $state('');

  const listen = $derived(`${far ? host.trim() : isLocal(startHost) ? startHost : LOCAL}:${port}`);
  // The server refuses to answer other computers without a token.
  const protect = $derived(far || wanted);
  const token = $derived.by(() => {
    if (!protect) return metrics?.token ? 'none' : 'keep';
    return metrics?.token && !renew ? 'keep' : 'new';
  });

  const send: Send = async (step) => {
    const body = { enabled, listen, token, ...step };
    const answer = await ask(api.POST('/api/v1/integrations/metrics', { body }));
    created = answer.token ?? '';
    return answer.plan;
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
    renew = false;
    await refresh();
    // The address is opened right after the change.
    setTimeout(refresh, 1000);
  }

  const target = $derived.by(() => {
    if (!metrics) return '';
    const [ip, number] = split(metrics.listen);
    return ip === '0.0.0.0' || ip === '[::]' ? `ADDRESS-OF-THIS-SERVER:${number}` : metrics.listen;
  });
  const example = $derived(
    [
      'scrape_configs:',
      '  - job_name: rakitra-waf',
      ...(metrics?.token ? ['    authorization: {credentials_file: /path/to/token}'] : []),
      `    static_configs: [{targets: ['${target}']}]`,
    ].join('\n'),
  );
</script>

<div class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  {#if metrics?.error}
    <Verdict
      look="danger"
      title={t('Monitoring cannot start')}
      text={t('The address {listen} cannot be opened: {error}', { listen: metrics.listen, error: said(metrics.error) })}
    />
  {:else if metrics?.listening}
    <Verdict
      look="good"
      title={t('Ready to be read')}
      text={t('The numbers are at http://{target}/metrics', { target })}
    />
  {:else if metrics}
    <Verdict look="neutral" title={t('Starting…')} text={t('The address opens in a moment.')} />
  {/if}
  <form onsubmit={save}>
    <Section
      icon={ChartLine}
      title={t('Share the numbers')}
      about={t('Only totals, for example the number of requests per application. Nothing about single visitors or what they sent.')}
    >
      {#snippet action()}
        <Switch label={t('Share the numbers')} bare bind:checked={enabled} />
      {/snippet}
      {#if enabled}
        <fieldset>
          <legend class="mb-2 font-semibold">{t('Where does your monitoring program run?')}</legend>
          <div class="grid gap-3 md:grid-cols-2">
            <Option
              icon={Server}
              name="metrics-from"
              title={t('On this server')}
              text={t('Other computers cannot read the numbers.')}
              tag={t('Safest')}
              checked={!far}
              onselect={() => (far = false)}
            />
            <Option
              icon={Network}
              name="metrics-from"
              title={t('On another computer')}
              text={t('It needs a token. The connection is not encrypted, so use a private network.')}
              checked={far}
              onselect={() => (far = true)}
            />
          </div>
        </fieldset>
        <div class="grid gap-4 sm:grid-cols-2">
          {#if far}
            <Field
              label={t('IP of this server to use')}
              hint={t('0.0.0.0 means every address it has. Better is only the private one.')}
              required
              bind:value={host}
            />
          {/if}
          <Field
            label={t('Port')}
            hint={t('9100 is fine, unless another program uses it.')}
            inputmode="numeric"
            pattern="[0-9]+"
            required
            bind:value={port}
          />
        </div>
        {#if !far}
          <Switch
            label={t('Ask for a token')}
            hint={t('Useful when other people can sign in to this server.')}
            bind:checked={wanted}
          />
        {/if}
        {#if protect && metrics?.token}
          <Switch
            label={t('Replace the token')}
            hint={t('The current one stops working. Do this when others may have seen it.')}
            bind:checked={renew}
          />
        {/if}
      {/if}
      {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
      <div class="flex justify-end"><Button type="submit">{t('Review and save')}</Button></div>
    </Section>
  </form>
  {#if metrics}
    <Section
      icon={FileCode}
      title={t('Connect Prometheus')}
      about={t('Add this to prometheus.yml, and restart Prometheus. Grafana then reads from Prometheus.')}
    >
      <Snippet text={example} />
      {#if metrics.token}
        <p class="text-muted-foreground">
          {t('Put the token in a file that only Prometheus can read, and write its path in the example.')}
        </p>
      {/if}
    </Section>
  {/if}
</div>

{#if plan}
  <Review title={t('Monitoring')} {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}
{#if created && !plan}
  <Once
    title={t('Token for monitoring')}
    secret={created}
    about={t('This is shown only once. Save it in a file that your monitoring program can read.')}
    onclose={() => (created = '')}
  />
{/if}

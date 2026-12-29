<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Visits an application through the proxy, and shows whether it is protected (W05, W06). -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  let { name }: { name: string } = $props();
  let result = $state.raw<Schemas['AppCheck']>();
  let busy = $state(false);
  let error = $state('');
  let open = $state('');
  const requests = $derived(
    result ? [[t('Normal visit'), result.visit] as const, [t('Sample attack'), result.attack] as const] : [],
  );

  async function check() {
    busy = true;
    error = '';
    try {
      result = await ask(api.POST('/api/v1/apps/{name}/check', { params: { path: { name } } }));
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Section
  icon={CircleCheck}
  title={t('Is it working?')}
  about={t('Checks your DNS, opens the front page through Rakitra WAF, and sends a harmless sample attack. In Detect mode the sample also reaches your application.')}
>
  {#snippet action()}
    <Button variant="outline" disabled={busy} onclick={check}>
      {busy ? t('Testing…') : result ? t('Test again') : t('Test now')}
    </Button>
  {/snippet}
  {#if error}<Notice kind="danger">{error}</Notice>{/if}
  {#if result}
    <dl role="status" class="space-y-3">
      {#each result.domains as { domain, addresses, here } (domain)}
        <div>
          <dt class="font-semibold wrap-anywhere">{t('DNS {domain}', { domain })}</dt>
          <dd class="wrap-anywhere">
            {#if here}
              <span class="text-success">✓</span> {t('Points to this server ({value})', { value: addresses.join(', ') })}
            {:else if addresses.length}
              <span class="text-warning">⚠</span> {t("Points to {value}. Make sure that is this server's public address, or a CDN in front of it.", { value: addresses.join(', ') })}
            {:else}
              <span class="text-danger">✕</span> {t("Not found. Create a DNS record that points to this server's public address.")}
            {/if}
          </dd>
        </div>
      {/each}
      {#each requests as [title, request] (title)}
        <div>
          <dt class="font-semibold">{title}</dt>
          <dd class="wrap-anywhere">
            <span class={request.passed ? 'text-success' : 'text-danger'}>
              {request.passed ? '✓' : '✕'}
            </span>
            {said(request.message)}{#if request.milliseconds != null}{t(', {milliseconds} ms', { milliseconds: request.milliseconds })}{/if}.
            {#if request.event && session.can('events:read')}
              <button type="button" class="link" onclick={() => (open = request.event ?? '')}>
                {t('View event')}
              </button>
            {/if}
          </dd>
        </div>
      {/each}
    </dl>
  {/if}
</Section>
{#if open}<EventDetail id={open} onclose={() => (open = '')} />{/if}

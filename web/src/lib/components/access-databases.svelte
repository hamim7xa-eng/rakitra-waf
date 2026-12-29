<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The GeoIP databases (DT-12). -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Globe from '@lucide/svelte/icons/globe';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import { formatDate } from '$lib/format';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { databases: Schemas['GeoDatabase'][]; onchange: () => Promise<void> };
  let { databases, onchange }: Props = $props();
  const kinds = [
    ['country', t('Country')],
    ['asn', t('Network (ASN)')],
  ] as const;
  /** Months after which addresses have moved to other owners. */
  const OLD = 90 * 24 * 60 * 60 * 1000;
  let busy = $state('');
  let error = $state('');
  let done = $state('');

  async function install(kind: string, input: HTMLInputElement) {
    const file = input.files?.[0];
    if (!file) return;
    busy = kind;
    error = done = '';
    try {
      const answer = await ask(
        api.POST('/api/v1/geoip/{kind}', {
          params: { path: { kind } },
          // The browser reads the file while it sends it.
          body: file as unknown as number[],
          bodySerializer: (body) => body as unknown as File,
          headers: { 'Content-Type': 'application/octet-stream' },
        }),
      );
      done = said(answer.message);
      await onchange();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = '';
      input.value = '';
    }
  }
</script>

<div class="mt-6">
  <Section
    icon={Globe}
    title={t('Location databases')}
    about={t('They tell which country and network an IP belongs to. Their licenses do not allow us to include them. Download an .mmdb file, for example from MaxMind or DB-IP, and upload it here.')}
  >
    <ul class="divide-y">
      {#each kinds as [kind, label] (kind)}
        {@render database(kind, label, databases.find((item) => item.kind === kind))}
      {/each}
    </ul>
    {#if done}<Notice kind="success">{done}</Notice>{/if}
    {#if error}<Notice kind="danger">{error}</Notice>{/if}
  </Section>
</div>

{#snippet database(kind: string, label: string, found: Schemas['GeoDatabase'] | undefined)}
  <li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
    <div class="min-w-0 flex-1 basis-56">
      <p class="font-semibold">{label}</p>
      <p class="wrap-anywhere text-muted-foreground">
        {#if found}
          <span class="text-success">{t('✓ Installed')}</span> · {t('{name}, made on {date}', { name: found.name, date: formatDate(found.built) })}
        {:else}{t('Not installed')}{/if}
      </p>
      {#if found && Date.now() - found.built > OLD}
        <p class="text-warning">{t('⚠ More than 3 months old. Some IPs may have moved since.')}</p>
      {/if}
    </div>
    {#if session.can('config:write')}
      <label
        class="inline-flex min-h-10 cursor-pointer items-center rounded-control border px-4 font-semibold hover:bg-background has-disabled:opacity-50 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
      >
        {busy === kind ? t('Uploading…') : found ? t('Replace') : t('Upload')}
        <input
          type="file"
          accept=".mmdb"
          aria-label={t('Upload {label} database', { label })}
          class="sr-only"
          disabled={busy !== ''}
          onchange={(event) => install(kind, event.currentTarget)}
        />
      </label>
    {/if}
  </li>
{/snippet}

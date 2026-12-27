<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The GeoIP databases (DT-12). -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Card from '$lib/components/ui/card.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatDate } from '$lib/format';
  import { session } from '$lib/session.svelte';

  type Props = { databases: Schemas['GeoDatabase'][]; onchange: () => Promise<void> };
  let { databases, onchange }: Props = $props();
  const kinds = [
    ['country', 'Country'],
    ['asn', 'ASN'],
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
      done = answer.message;
      await onchange();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = '';
      input.value = '';
    }
  }
</script>

<Card class="mt-6">
  <h2 class="text-section-title font-semibold">GeoIP databases</h2>
  <p class="mb-3 text-muted-foreground">
    These map an IP to its country and ASN. Rakitra WAF does not ship them because of their licenses.
    Download an .mmdb file, for example from MaxMind or DB-IP, and upload it here.
  </p>
  <ul class="space-y-3">
    {#each kinds as [kind, label] (kind)}
      {@render database(kind, label, databases.find((item) => item.kind === kind))}
    {/each}
  </ul>
  {#if done}<Notice kind="success" class="mt-3">{done}</Notice>{/if}
  {#if error}<Notice kind="danger" class="mt-3">{error}</Notice>{/if}
</Card>

{#snippet database(kind: string, label: string, found: Schemas['GeoDatabase'] | undefined)}
  <li class="flex flex-wrap items-center gap-x-4 gap-y-2">
    <strong class="w-16">{label}</strong>
    <span class="min-w-40 flex-1">
      {#if found}
        {found.name}, built {formatDate(found.built)}
        {#if Date.now() - found.built > OLD}
          <br /><span class="text-warning">⚠ More than 3 months old. Some IPs may have moved since.</span>
        {/if}
      {:else}Not installed{/if}
    </span>
    {#if session.can('config:write')}
      <label class="flex flex-wrap items-center gap-2">
        <span>{busy === kind ? 'Uploading…' : found ? 'Replace' : 'Upload'}</span>
        <input
          type="file"
          accept=".mmdb"
          aria-label="Upload {label} database"
          class="field max-w-64 py-2"
          disabled={busy !== ''}
          onchange={(event) => install(kind, event.currentTarget)}
        />
      </label>
    {/if}
  </li>
{/snippet}

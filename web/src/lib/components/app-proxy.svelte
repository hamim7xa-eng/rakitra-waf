<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W07 -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import type { Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import UpstreamTest from '$lib/components/upstream-test.svelte';

  type Props = { settings: Settings; app?: Schemas['App'] };
  let { settings = $bindable(), app }: Props = $props();
  /** The server reports addresses without `http://`, and with a port. */
  const health = (address: string) => {
    const host = address.replace(/^https?:\/\//, '');
    const found = app?.upstreams.find((item) => item.address === host || item.address.startsWith(`${host}:`));
    return found ? (found.healthy ? '✓ healthy' : '✕ failing') : '-';
  };
  const add = () => settings.upstreams.push({ address: '', weight: 1, backup: false });
  const optional = (text: string) => text.trim() || null;
</script>

<Card>
  <Lines label="Domain" required bind:value={settings.domains} />
</Card>
<Card>
  <div class="mb-3 flex items-center justify-between gap-4">
    <h2 class="text-section-title font-semibold">Upstream</h2>
    <Button variant="outline" onclick={add}>+ Upstream</Button>
  </div>
  <table class="table">
    <thead>
      <tr><th>Address</th><th>Weight</th><th>Role</th><th>Health</th><th>Manage</th></tr>
    </thead>
    <tbody>
      {#each settings.upstreams as upstream, index (index)}
        <tr>
          <td>
            <input
              class="field font-mono text-xs/5"
              aria-label="Upstream address {index + 1}"
              placeholder="10.0.0.11:3000"
              required
              bind:value={upstream.address}
            />
          </td>
          <td data-label="Weight">
            <input
              type="number"
              min="1"
              max="1000"
              class="field max-w-24"
              aria-label="Upstream weight {index + 1}"
              required
              bind:value={upstream.weight}
            />
          </td>
          <td data-label="Role">
            <select
              class="field max-w-36"
              aria-label="Upstream role {index + 1}"
              bind:value={upstream.backup}
            >
              <option value={false}>Primary</option>
              <option value={true}>Backup</option>
            </select>
          </td>
          <td data-label="Health">{health(upstream.address)}</td>
          <td>
            <div class="flex flex-wrap items-center gap-2">
            <UpstreamTest
              {settings}
              address={upstream.address}
              label="Test upstream connection {index + 1}"
            />
            <Button
              variant="outline"
              aria-label="Delete upstream {index + 1}"
              disabled={settings.upstreams.length === 1}
              onclick={() => settings.upstreams.splice(index, 1)}>Delete</Button
            >
            </div>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <Field label="Load balancing" class="mt-4 max-w-xs">
    {#snippet control(id)}
      <select {id} class="field" bind:value={settings.balance}>
        <option value="round_robin">Round robin by weight</option>
        <option value="least_connections">Least connections</option>
        <option value="ip_hash">Sticky per client IP</option>
      </select>
    {/snippet}
  </Field>
</Card>
<Card class="space-y-4">
  <h2 class="text-section-title font-semibold">Health check</h2>
  <Check
    label="Check upstreams regularly"
    checked={settings.health_check !== null}
    onchange={(on) =>
      (settings.health_check = on
        ? { path: '/', interval_seconds: 10, timeout_seconds: 2, failures: 3 }
        : null)}
  />
  {#if settings.health_check}
    <div class="grid gap-4 sm:grid-cols-2 md:grid-cols-4">
      <Field label="Path" required bind:value={settings.health_check.path} />
      <Field
        label="Interval (seconds)"
        type="number"
        min="1"
        required
        bind:value={settings.health_check.interval_seconds}
      />
      <Field
        label="Timeout (seconds)"
        type="number"
        min="1"
        required
        bind:value={settings.health_check.timeout_seconds}
      />
      <Field
        label="Consecutive failures"
        type="number"
        min="1"
        required
        bind:value={settings.health_check.failures}
      />
    </div>
  {/if}
</Card>
<Card class="space-y-4">
  <h2 class="text-section-title font-semibold">Real client IP</h2>
  <p class="text-muted-foreground">
    Fill this in when a CDN or proxy sits in front of Rakitra WAF. Without it, client IP headers are
    ignored because they can be forged.
  </p>
  <div class="grid gap-4 md:grid-cols-2">
    <Lines
      label="Trusted proxies"
      hint="IP or CIDR, one per line."
      placeholder="10.0.0.0/8"
      bind:value={settings.client_ip.trusted_proxies}
    />
    <Field label="Header" required bind:value={settings.client_ip.header} />
  </div>
</Card>
<Card class="space-y-4">
  <h2 class="text-section-title font-semibold">Connection</h2>
  <Check label="Forward WebSocket" bind:checked={settings.websocket} />
  <Check label="HTTP/2 to upstream" bind:checked={settings.upstream_http2} />
  <div class="grid gap-4 md:grid-cols-2">
    <Field
      label="Connection timeout (seconds)"
      type="number"
      min="1"
      required
      bind:value={settings.timeouts.connect_seconds}
    />
    <Field
      label="Response timeout (seconds)"
      type="number"
      min="1"
      required
      bind:value={settings.timeouts.read_seconds}
    />
  </div>
  <Check
    label="Verify HTTPS upstream certificates"
    hint="Without this, the application's responses can be forged on the network between the servers."
    bind:checked={settings.upstream_tls.verify}
  />
  <div class="grid gap-4 md:grid-cols-2">
    <Field
      label="Name in the upstream certificate"
      hint="If it differs from the address."
      bind:value={
        () => settings.upstream_tls.server_name ?? '',
        (text) => (settings.upstream_tls.server_name = optional(text))
      }
    />
    <Field
      label="File CA upstream"
      hint="Path to a PEM file on the server."
      bind:value={
        () => settings.upstream_tls.ca ?? '', (text) => (settings.upstream_tls.ca = optional(text))
      }
    />
  </div>
</Card>

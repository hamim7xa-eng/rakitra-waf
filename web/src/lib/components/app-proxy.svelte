<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W07 -->
<script lang="ts">
  import Cable from '@lucide/svelte/icons/cable';
  import Cloud from '@lucide/svelte/icons/cloud';
  import Globe from '@lucide/svelte/icons/globe';
  import HeartPulse from '@lucide/svelte/icons/heart-pulse';
  import Server from '@lucide/svelte/icons/server';
  import type { Schemas } from '$lib/api/client';
  import { cleanDomain, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Amount from '$lib/components/ui/amount.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import Tags from '$lib/components/ui/tags.svelte';
  import UpstreamTest from '$lib/components/upstream-test.svelte';

  type Props = { settings: Settings; app?: Schemas['App'] };
  let { settings = $bindable(), app }: Props = $props();
  /** The server reports addresses without `http://`, and with a port. */
  const health = (address: string) => {
    const host = address.replace(/^https?:\/\//, '');
    const found = app?.upstreams.find((item) => item.address === host || item.address.startsWith(`${host}:`));
    return found?.healthy;
  };
  const add = () => settings.upstreams.push({ address: '', weight: 1, backup: false });
  const balancing: Record<string, string> = {
    round_robin: 'Each server gets its turn. A server with a higher weight gets more requests.',
    least_connections: 'The next request goes to the server that is the least busy.',
    ip_hash: 'A visitor always returns to the same server. For applications that keep sessions in memory.',
  };
  const optional = (text: string) => text.trim() || null;
</script>

<Section
  icon={Globe}
  title="Domains"
  about="The names visitors use. Requests for any other name are refused."
>
  <Tags label="Domain" required clean={cleanDomain} bind:value={settings.domains} />
</Section>
<Section
  icon={Server}
  title="Your application"
  about="Where good requests are sent. With more than one server, the work is divided between them."
>
  {#snippet action()}
    <Button variant="outline" onclick={add}>+ Server</Button>
  {/snippet}
  <ul class="space-y-3">
    {#each settings.upstreams as upstream, index (index)}
      <li class="space-y-3 rounded-control border p-4">
        <div class="flex flex-wrap items-center gap-2">
          <input
            class="field min-w-0 flex-1 basis-52 font-mono text-xs/5"
            aria-label="Application address {index + 1}"
            placeholder="10.0.0.11:3000"
            autocapitalize="off"
            spellcheck="false"
            required
            bind:value={upstream.address}
          />
          <UpstreamTest {settings} address={upstream.address} label="Test address {index + 1}" />
          <Button
            variant="ghost"
            aria-label="Remove address {index + 1}"
            disabled={settings.upstreams.length === 1}
            onclick={() => settings.upstreams.splice(index, 1)}>Remove</Button
          >
        </div>
        <div class="flex flex-wrap items-center gap-x-6 gap-y-3">
          {#if health(upstream.address) === true}
            <span class="text-success">✓ Online</span>
          {:else if health(upstream.address) === false}
            <span class="text-danger">✕ Does not respond</span>
          {/if}
          {#if settings.upstreams.length > 1}
            <label class="flex items-center gap-2">
              Weight
              <input
                type="number"
                min="1"
                max="1000"
                class="field w-20"
                required
                bind:value={upstream.weight}
              />
            </label>
            <label class="flex items-center gap-2">
              Used
              <select class="field w-auto" bind:value={upstream.backup}>
                <option value={false}>Always</option>
                <option value={true}>Only when the others are down</option>
              </select>
            </label>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
  {#if settings.upstreams.length > 1}
    <div>
      <p class="mb-1 font-semibold" aria-hidden="true">How to divide the work</p>
      <div class="flex">
        <Choice
          label="How to divide the work"
          options={[
            { value: 'round_robin', label: 'In turns' },
            { value: 'least_connections', label: 'Least busy' },
            { value: 'ip_hash', label: 'Same server' },
          ]}
          bind:value={
            () => settings.balance,
            (value) => (settings.balance = value as Settings['balance'])
          }
        />
      </div>
      <p class="mt-1 text-muted-foreground">{balancing[settings.balance]}</p>
    </div>
  {/if}
</Section>
<Section
  icon={HeartPulse}
  title="Health check"
  about="Visits your application regularly. A server that stops responding gets no visitors until it is back."
>
  {#snippet action()}
    <Switch
      bare
      label="Check servers regularly"
      checked={settings.health_check !== null}
      onchange={(on) =>
        (settings.health_check = on
          ? { path: '/', interval_seconds: 10, timeout_seconds: 2, failures: 3 }
          : null)}
    />
  {/snippet}
  {#if settings.health_check}
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Page to visit"
        hint="A light page that always works, for example /health."
        required
        bind:value={settings.health_check.path}
      />
      <Field
        label="Take a server out after"
        hint="Failed checks in a row."
        type="number"
        min="1"
        required
        bind:value={settings.health_check.failures}
      />
      <Amount label="Check every" kind="time" bind:value={settings.health_check.interval_seconds} />
      <Amount
        label="Wait for an answer"
        kind="time"
        bind:value={settings.health_check.timeout_seconds}
      />
    </div>
  {/if}
</Section>
<Section
  icon={Cloud}
  title="CDN or proxy in front"
  about="Fill this in if visitors come through Cloudflare, a load balancer, or another proxy. Otherwise all of them seem to have the address of that proxy, and limits and blocks hit everyone at once."
>
  <Tags
    label="Trusted proxies"
    hint="IP addresses or ranges of the CDN or proxy. Leave empty when visitors connect directly."
    placeholder="10.0.0.0/8"
    bind:value={settings.client_ip.trusted_proxies}
  />
  {#if settings.client_ip.trusted_proxies.length}
    <Field
      label="Header with the visitor's address"
      hint="Most proxies use x-forwarded-for. Cloudflare also sends cf-connecting-ip."
      required
      class="max-w-md"
      bind:value={settings.client_ip.header}
    />
  {/if}
</Section>
<Section
  icon={Cable}
  title="Connection to your application"
  about="The defaults suit most applications."
>
  <Switch
    label="Allow WebSocket"
    hint="For live updates, such as chat and notifications."
    bind:checked={settings.websocket}
  />
  <Switch
    label="Use HTTP/2"
    hint="Needed for gRPC. Leave it off for ordinary websites."
    bind:checked={settings.upstream_http2}
  />
  <div class="grid gap-4 sm:grid-cols-2">
    <Amount
      label="Longest wait for a connection"
      kind="time"
      bind:value={settings.timeouts.connect_seconds}
    />
    <Amount
      label="Longest silence during an answer"
      hint="Make this longer for slow reports or exports."
      kind="time"
      bind:value={settings.timeouts.read_seconds}
    />
  </div>
  <details class="rounded-control border p-4">
    <summary class="cursor-pointer font-semibold">
      Only when the application itself uses HTTPS (https:// in its address)
    </summary>
    <div class="mt-4 space-y-5">
      <Switch
        label="Verify its certificate"
        hint="Without this, someone on the network between the servers can pretend to be your application."
        bind:checked={settings.upstream_tls.verify}
      />
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label="Name in its certificate"
          hint="If it differs from the address."
          bind:value={
            () => settings.upstream_tls.server_name ?? '',
            (text) => (settings.upstream_tls.server_name = optional(text))
          }
        />
        <Field
          label="Your own certificate authority"
          hint="Path to a PEM file on this server."
          bind:value={
            () => settings.upstream_tls.ca ?? '',
            (text) => (settings.upstream_tls.ca = optional(text))
          }
        />
      </div>
    </div>
  </details>
</Section>

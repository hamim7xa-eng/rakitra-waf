<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W08 -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import { certificateText, type Extras, type Settings } from '$lib/apps';
  import TlsSource from '$lib/components/tls-source.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import { Resource } from '$lib/resource.svelte';

  type Props = { settings: Settings; extras: Extras; app?: Schemas['App'] };
  let { settings = $bindable(), extras = $bindable(), app }: Props = $props();
  const options = new Resource(() => ask(api.GET('/api/v1/app-options')));
</script>

{#if app?.certificate}
  <Card>
    <h2 class="mb-2 text-section-title font-semibold">Active certificate</h2>
    <p>{certificateText(app)}</p>
    {#if app.certificate.fingerprint}
      <p class="font-mono text-xs/5 wrap-anywhere text-muted-foreground">
        SHA-256 {app.certificate.fingerprint}
      </p>
    {/if}
    {#if app.certificate.error}<p class="text-danger">✕ {app.certificate.error}</p>{/if}
  </Card>
{/if}
<Card class="space-y-4">
  <Load resource={options}>
    {#snippet children(data)}
      <div class="space-y-4">
        <TlsSource bind:tls={settings.tls} bind:extras options={data} files />
      </div>
    {/snippet}
  </Load>
  {#if settings.tls}
    <Field label="Minimum TLS version" class="max-w-xs">
      {#snippet control(id)}
        {#if settings.tls}
          <select {id} class="field" bind:value={settings.tls.min_version}>
            <option value="1.2">1.2</option>
            <option value="1.3">1.3</option>
          </select>
        {/if}
      {/snippet}
    </Field>
    <Check label="Redirect HTTP to HTTPS" bind:checked={settings.tls.redirect} />
    <Check
      label="HSTS"
      hint="Turn this on once HTTPS has proven stable: browsers remember it for a year."
      bind:checked={settings.tls.hsts}
    />
  {/if}
</Card>

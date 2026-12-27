<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Where the certificate of an application comes from (W05, W08). -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import type { Extras, Settings } from '$lib/apps';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';

  type Props = {
    tls: Settings['tls'];
    extras: Extras;
    options: Schemas['AppOptions'];
    /** Also offers files that already are on the server. */
    files?: boolean;
  };
  let { tls = $bindable(), extras = $bindable(), options, files = false }: Props = $props();
  type Source = 'acme' | 'upload' | 'files' | 'none';
  const source: Source = $derived(
    !tls ? 'none' : extras.certificate ? 'upload' : tls.acme ? 'acme' : 'files',
  );
  const sources = $derived<[Source, string, boolean][]>([
    ['acme', options.acme ? 'Automatic (ACME)' : "Automatic (Let's Encrypt)", options.https && options.http],
    ['upload', 'Upload a certificate', options.https],
    ...(files ? [['files', 'Files on the server', options.https] as [Source, string, boolean]] : []),
    ['none', 'No TLS', true],
  ]);

  function choose(next: Source) {
    extras = {
      ...extras,
      acme: next === 'acme' && !options.acme ? { email: '', accept_terms: false } : null,
      certificate: next === 'upload' ? { certificate: '', key: '' } : null,
    };
    if (next === 'none') {
      tls = null;
      return;
    }
    const file = next === 'files' ? '' : null;
    const { min_version, redirect, hsts } = tls ?? {
      min_version: '1.2' as const,
      redirect: true,
      hsts: false,
    };
    tls = { acme: next === 'acme', certificate: file, key: file, min_version, redirect, hsts };
  }

  async function read(event: Event & { currentTarget: HTMLInputElement }, part: 'certificate' | 'key') {
    const file = event.currentTarget.files?.[0];
    const text = file ? await file.text() : '';
    if (extras.certificate) extras.certificate[part] = text;
  }
</script>

<fieldset>
  <legend class="mb-3 text-section-title font-semibold">Certificate source</legend>
  <div class="flex flex-wrap gap-x-6 gap-y-2">
    {#each sources as [value, label, possible] (value)}
      <label class="flex items-center gap-2 has-disabled:text-muted-foreground">
        <input
          type="radio"
          name="source"
          checked={source === value}
          disabled={!possible && source !== value}
          onchange={() => choose(value)}
        />
        {label}
      </label>
    {/each}
  </div>
</fieldset>
{#if !options.https}
  <Notice kind="warning">
    The proxy does not accept HTTPS yet. Set <code class="font-mono text-xs/4">proxy.listen_tls</code>, for
    example 0.0.0.0:443, in Settings, Configuration. Then restart the rakitra-waf service.
  </Notice>
{:else if !options.http}
  <p class="text-muted-foreground">
    Automatic certificates need a proxy that also accepts HTTP, through
    <code class="font-mono text-xs/4">proxy.listen</code>.
  </p>
{/if}
{#if source === 'none'}
  <Notice kind="warning">
    Without TLS, anyone on the network can read and change requests.
  </Notice>
{:else if source === 'acme'}
  <p class="text-muted-foreground">
    Issued and renewed automatically. The domain must already point to this server, and port 80 must be
    reachable from the internet.
  </p>
  {#if extras.acme}
    <Field
      label="Email"
      hint="Optional. The certificate authority uses it to send warnings."
      type="email"
      class="max-w-md"
      bind:value={extras.acme.email}
    />
    <label class="flex items-start gap-2">
      <input type="checkbox" class="mt-1" required bind:checked={extras.acme.accept_terms} />
      <span>
        I accept
        <a
          href="https://letsencrypt.org/repository/"
          target="_blank"
          rel="noreferrer"
          class="link">Let's Encrypt terms of service</a
        >
      </span>
    </label>
  {/if}
{:else if source === 'upload' && extras.certificate}
  <div class="grid gap-4 md:grid-cols-2">
    <Field
      label="Certificate"
      hint={extras.certificate.certificate
        ? '✓ Loaded.'
        : 'PEM file: the certificate, followed by its intermediates.'}
      type="file"
      accept=".pem,.crt,.cer"
      required={!extras.certificate.certificate}
      onchange={(event) => read(event, 'certificate')}
    />
    <Field
      label="Private key"
      hint={extras.certificate.key
        ? '✓ Loaded.'
        : 'PEM file without a password. Stored on the server and never shown again.'}
      type="file"
      accept=".pem,.key"
      required={!extras.certificate.key}
      onchange={(event) => read(event, 'key')}
    />
  </div>
{:else if tls}
  <p class="text-muted-foreground">
    Paths to PEM files on the server. They are read again when the configuration is applied or reloaded.
  </p>
  <div class="grid gap-4 md:grid-cols-2">
    <Field label="Certificate file" required bind:value={tls.certificate} />
    <Field label="Key file" required bind:value={tls.key} />
  </div>
{/if}

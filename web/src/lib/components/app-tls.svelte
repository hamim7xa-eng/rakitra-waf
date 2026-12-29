<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W08 -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Lock from '@lucide/svelte/icons/lock';
  import Shield from '@lucide/svelte/icons/shield';
  import { api, ask, type Schemas } from '$lib/api/client';
  import { certificateText, type Extras, type Settings } from '$lib/apps';
  import TlsSource from '$lib/components/tls-source.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { settings: Settings; extras: Extras; app?: Schemas['App'] };
  let { settings = $bindable(), extras = $bindable(), app }: Props = $props();
  const options = new Resource(() => ask(api.GET('/api/v1/app-options')));
</script>

{#if app?.certificate}
  <Section icon={CircleCheck} title={t('Certificate in use')} about={certificateText(app)}>
    {#if app.certificate.fingerprint}
      <p class="font-mono text-xs/5 wrap-anywhere text-muted-foreground">
        {t('SHA-256 {fingerprint}', { fingerprint: app.certificate.fingerprint })}
      </p>
    {/if}
    {#if app.certificate.error}<p class="text-danger">✕ {said(app.certificate.error)}</p>{/if}
  </Section>
{/if}
<Section
  icon={Lock}
  title={t('Certificate')}
  about={t('Shows browsers that this really is your website, and encrypts what visitors send.')}
>
  <Load resource={options}>
    {#snippet children(data)}
      <div class="space-y-4">
        <TlsSource bind:tls={settings.tls} bind:extras options={data} files />
      </div>
    {/snippet}
  </Load>
</Section>
{#if settings.tls}
  <Section icon={Shield} title={t('How strict to be')}>
    <Switch
      label={t('Send visitors to HTTPS')}
      hint={t('Someone who opens http:// ends up at https://.')}
      bind:checked={settings.tls.redirect}
    />
    <Switch
      label={t('Make browsers remember HTTPS (HSTS)')}
      hint={t('Turn this on when HTTPS has worked well for a while. Browsers refuse plain HTTP for a year, and you cannot take that back quickly.')}
      bind:checked={settings.tls.hsts}
    />
    <div>
      <p class="mb-1 font-semibold" aria-hidden="true">{t('Oldest TLS version')}</p>
      <div class="flex">
        <Choice
          label={t('Oldest TLS version')}
          options={[
            { value: '1.2', label: 'TLS 1.2' },
            { value: '1.3', label: 'TLS 1.3' },
          ]}
          bind:value={
            () => settings.tls?.min_version ?? '1.2',
            (value) => {
              if (settings.tls) settings.tls.min_version = value as '1.2' | '1.3';
            }
          }
        />
      </div>
      <p class="mt-1 text-muted-foreground">
        {t('TLS 1.2 also works for older phones and programs. TLS 1.3 only for recent ones.')}
      </p>
    </div>
  </Section>
{/if}

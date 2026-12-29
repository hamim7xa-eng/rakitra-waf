<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W38, updates -->
<script lang="ts">
  import PackageOpen from '@lucide/svelte/icons/package-open';
  import Rocket from '@lucide/svelte/icons/rocket';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import RestartNote from '$lib/components/restart-note.svelte';
  import Snippet from '$lib/components/snippet.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';
  import { said } from '$lib/server-text';

  const updates = new Resource(() => ask(api.GET('/api/v1/updates')));
  let busy = $state(false);
  let done = $state('');
  let error = $state('');

  async function attempt(work: () => Promise<string>) {
    busy = true;
    done = error = '';
    try {
      done = await work();
      await updates.refresh();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const prepared = (version: string) =>
    t('Version {version} is ready, and its signature is valid. Restart the service to install it.', { version });

  const check = () =>
    attempt(async () => {
      const found = await ask(api.POST('/api/v1/updates/check'));
      return found.available ? '' : t('You already have the newest version.');
    });

  const download = () =>
    attempt(async () => prepared((await ask(api.POST('/api/v1/updates/download'))).version));

  const cancel = () =>
    attempt(async () => said((await ask(api.POST('/api/v1/updates/cancel'))).message));

  async function upload(input: HTMLInputElement) {
    const file = input.files?.[0];
    if (!file) return;
    await attempt(async () => {
      const staged = await ask(
        api.POST('/api/v1/updates/upload', {
          // The file as it is, not as JSON.
          body: file as unknown as number[],
          bodySerializer: (body) => body as unknown as Blob,
          headers: { 'Content-Type': 'application/octet-stream' },
        }),
      );
      return prepared(staged.version);
    });
    input.value = '';
  }

  function verdict(found: Schemas['Updates']) {
    if (found.pending) {
      return {
        look: 'warning' as const,
        title: t('Restart the service to install version {version}', { version: found.pending.version }),
        text: t('Until then, version {version} keeps running.', { version: found.version }),
      };
    }
    if (!found.trusted) {
      return {
        look: 'neutral' as const,
        title: t('You run version {version}', { version: found.version }),
        text: t('This program was built without a key to check releases, so it cannot update itself. Install a new version the way you installed this one.'),
      };
    }
    return {
      look: 'neutral' as const,
      title: t('You run version {version}', { version: found.version }),
      text: found.source
        ? t('New versions come from {source}. It is contacted only when you ask.', { source: found.source })
        : t('No address for new versions is set, so this page cannot look for them.'),
    };
  }
  const EXAMPLE = `update:
  url: https://releases.example.com`;
</script>

<Title
  text={t('Updates')}
  about={t('New versions repair mistakes and recognize new attacks. Only versions with a valid signature can be installed, and nothing installs itself.')}
/>
<Load resource={updates}>
  {#snippet children(found)}
    <div class="space-y-4">
      {#if done && !found.pending}<Notice kind="success">{done}</Notice>{/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <Verdict {...verdict(found)}>
        {#snippet action()}
          {#if found.pending}
            <Button variant="outline" disabled={busy} onclick={cancel}>{t('Cancel update')}</Button>
          {:else if found.trusted && found.source}
            <Button variant={found.available ? 'outline' : 'primary'} disabled={busy} onclick={check}>
              {busy ? t('Working…') : t('Check for updates')}
            </Button>
          {/if}
        {/snippet}
        {#if found.pending}
          <div class="space-y-3">
            <RestartNote />
            <p class="text-muted-foreground">
              <Say text={t('The signature is valid. The current version is kept, so you can go back with <code>sudo /usr/bin/rakitra-waf.previous update rollback</code>.')} />
            </p>
          </div>
        {/if}
      </Verdict>
      {#if found.available && !found.pending}
        <Section
          icon={Rocket}
          title={t('Version {version} is available', { version: found.available.version })}
          about={t('✓ Valid signature · {value} MB', { value: formatNumber(Math.ceil(found.available.bytes / 1024 / 1024)) })}
        >
          <div>
            <h3 class="font-semibold">{t('What is new')}</h3>
            <p class="max-w-prose wrap-anywhere whitespace-pre-wrap">
              {found.available.notes || t('The maker did not describe it.')}
            </p>
          </div>
          <div class="flex flex-wrap items-center justify-end gap-3">
            <p class="mr-auto text-muted-foreground">
              {t('Your website keeps running. The new version starts after you restart the service.')}
            </p>
            <Button disabled={busy} onclick={download}>
              {busy ? t('Working…') : t('Download and prepare')}
            </Button>
          </div>
        </Section>
      {/if}
      {#if found.trusted}
        <Section
          icon={PackageOpen}
          title={t('Install from a file')}
          about={t('For servers without internet. Get the .rkpkg file on another computer, and upload it here.')}
        >
          {#snippet action()}
            <label
              class="inline-flex min-h-10 cursor-pointer items-center rounded-control border px-4 font-semibold hover:bg-background has-disabled:opacity-50 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
            >
              {busy ? t('Working…') : t('Choose a file')}
              <input
                type="file"
                accept=".rkpkg"
                aria-label={t('Upload an update file')}
                class="sr-only"
                disabled={busy}
                onchange={(event) => upload(event.currentTarget)}
              />
            </label>
          {/snippet}
        </Section>
        {#if !found.source}
          <Section
            icon={Rocket}
            title={t('Look for updates here')}
            about={t('Add the address of the releases to the configuration. This page can then check it when you ask.')}
          >
            <Snippet text={EXAMPLE} />
          </Section>
        {/if}
      {/if}
      <p class="px-1 text-muted-foreground">{t('Built for {target}.', { target: found.target })}</p>
    </div>
  {/snippet}
</Load>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W20 and W23: rule sets such as CRS, virtual patches and threat feeds. -->
<script lang="ts">
  import Bandage from '@lucide/svelte/icons/bandage';
  import Package from '@lucide/svelte/icons/package';
  import Rss from '@lucide/svelte/icons/rss';
  import { api, ask, message } from '$lib/api/client';
  import Snippet from '$lib/components/snippet.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatExact, formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { ruleModes } from '$lib/rules';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  const sets = new Resource(() => ask(api.GET('/api/v1/rule-sets')));
  const feeds = new Resource(() => ask(api.GET('/api/v1/feeds')));
  const mayWrite = $derived(session.can('config:write'));
  let error = $state('');
  let busy = $state(false);

  async function change(action: () => Promise<unknown>) {
    error = '';
    busy = true;
    try {
      await action();
    } catch (problem) {
      error = message(problem);
    }
    busy = false;
    await feeds.refresh();
  }
  const check = () => change(() => ask(api.POST('/api/v1/feeds/patches/check')));
  const set = (id: string, mode: string | null) =>
    change(() =>
      ask(api.POST('/api/v1/feeds/patches/{id}', { params: { path: { id } }, body: { mode } })),
    );
  const modeText = (mode: string) => ruleModes[mode as keyof typeof ruleModes] ?? mode;
  const examples = {
    patches: `feeds:
  patches:
    url: "https://feeds.example.com/patch.json"
    public_key: /etc/rakitra-waf/patch.pem`,
    threat: `feeds:
  threat:
    - { name: botnet, url: "https://feeds.example.com/ip.txt", mode: detect }`,
    sets: `rule_sets:
  - { id: crs, path: /etc/rakitra-waf/crs, mode: detect, paranoia: 1 }`,
  };
</script>

{#snippet pill(mode: string)}
  <span
    class={[
      'rounded-full border px-2 text-xs/5 whitespace-nowrap',
      mode === 'block' ? 'text-success' : 'text-warning',
    ]}>{modeText(mode)}</span
  >
{/snippet}
{#snippet setup(text: string, example: string)}
  <p class="mb-3 text-muted-foreground">{text}</p>
  <Snippet text={example} />
{/snippet}

<Title
  text={t('Rule packages')}
  about={t('Rules and lists that others keep up to date. All of them are optional, and nothing installs itself.')}
/>
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<div class="space-y-4">
  <Load resource={feeds}>
    {#snippet children(data)}
      <Section
        icon={Bandage}
        title={t('Fixes for known holes')}
        about={t('Close a known hole in software you use, until you can update it. They are also called virtual patches.')}
      >
        {#snippet action()}
          {#if mayWrite && (data.patch_version || data.patches.length)}
            <Button variant="outline" disabled={busy} onclick={check}>{t('Check for new fixes')}</Button>
          {/if}
        {/snippet}
        {#if data.patches.length}
          <ul class="divide-y">
            {#each data.patches as patch (patch.id)}
              <li class="flex flex-wrap items-center gap-x-6 gap-y-3 py-3">
                <div class="min-w-0 flex-1 basis-64">
                  <p class="flex flex-wrap items-center gap-x-2 gap-y-1">
                    <strong class="wrap-anywhere">{patch.name}</strong>
                    {#if patch.applied}{@render pill(patch.applied)}{/if}
                    {#if patch.changed}<span class="text-info">{t('New version')}</span>{/if}
                  </p>
                  {#if patch.note}<p class="wrap-anywhere text-muted-foreground">{patch.note}</p>{/if}
                  <p class="font-mono text-xs/5 text-muted-foreground">{patch.id}</p>
                </div>
                {#if mayWrite}
                  {const applied = $derived(patch.applied)}
                  <div class="flex flex-wrap gap-2">
                    {#if applied}
                      <Button variant="ghost" disabled={busy} onclick={() => set(patch.id, null)}>
                        {t('Remove')}
                      </Button>
                      {#if patch.changed}
                        <Button variant="outline" disabled={busy} onclick={() => set(patch.id, applied)}>
                          {t('Update')}
                        </Button>
                      {/if}
                      <Button
                        variant="outline"
                        disabled={busy}
                        onclick={() => set(patch.id, applied === 'block' ? 'detect' : 'block')}
                      >
                        {applied === 'block' ? t('Only record') : t('Start to block')}
                      </Button>
                    {:else}
                      <Button disabled={busy} onclick={() => set(patch.id, 'detect')}>{t('Install')}</Button>
                    {/if}
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
          <p class="text-muted-foreground">
            {t('A new fix only records at first. Package version {patch_version}, with a checked signature.', { patch_version: data.patch_version })}
          </p>
        {:else}
          <div>
            {@render setup(
              t('Not used yet. Add the address and the public key of a source you trust to the configuration, and then check for fixes.'),
              examples.patches,
            )}
            {#if mayWrite}
              <Button variant="outline" class="mt-3" disabled={busy} onclick={check}>
                {t('Check for new fixes')}
              </Button>
            {/if}
          </div>
        {/if}
      </Section>
      <Section
        icon={Rss}
        title={t('Lists of dangerous IPs')}
        about={t('IPs that attacked others. They are downloaded again by themselves.')}
      >
        {#if data.threat.length}
          <ul class="divide-y">
            {#each data.threat as feed (feed.name)}
              <li class="flex flex-wrap items-center gap-x-6 gap-y-1 py-3">
                <p class="flex min-w-0 flex-1 basis-48 flex-wrap items-center gap-2">
                  <strong class="wrap-anywhere">{feed.name}</strong>
                  {@render pill(feed.mode)}
                </p>
                <p>{n(feed.addresses, '1 address', '{count} addresses')}</p>
                <p
                  class="text-muted-foreground"
                  title={feed.updated ? formatExact(feed.updated * 1000) : undefined}
                >
                  {feed.updated ? t('Updated {value}', { value: formatAway(feed.updated * 1000) }) : t('Not downloaded yet')}
                </p>
              </li>
            {/each}
          </ul>
        {:else}
          <div>
            {@render setup(t('Not used yet. Add a list to the configuration.'), examples.threat)}
          </div>
        {/if}
      </Section>
    {/snippet}
  </Load>
  <Load resource={sets}>
    {#snippet children(list)}
      <Section
        icon={Package}
        title={t('OWASP CRS and ModSecurity rules')}
        about={t('A large set of public rules. It finds more, but also makes more mistakes, so let it record first.')}
      >
        {#if list.length}
          <ul class="divide-y">
            {#each list as item (item.id)}
              <li class="py-3">
                <p class="flex flex-wrap items-center gap-2">
                  <strong class="wrap-anywhere">{item.id}</strong>
                  {@render pill(item.mode)}
                </p>
                <p class="text-muted-foreground">
                  {t('{rules} rules, strictness (paranoia level) {paranoia} of 4', { rules: formatNumber(item.rules), paranoia: item.paranoia })}
                </p>
                {#if item.error}<Notice kind="danger" class="mt-2">{said(item.error)}</Notice>{/if}
                {#if item.skipped.length}
                  <details class="mt-2">
                    <summary class="cursor-pointer">
                      {t('{count} lines are not supported and not used', { count: formatNumber(item.skipped.length) })}
                    </summary>
                    <ul class="mt-2 max-h-60 space-y-1 overflow-y-auto">
                      {#each item.skipped as line, index (index)}
                        <li class="wrap-anywhere">
                          <span class="font-mono text-xs/4">{line.file}:{line.line}</span>
                          {said(line.reason)}
                        </li>
                      {/each}
                    </ul>
                  </details>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <div>
            {@render setup(
              t('Not used yet. Download the rules, for example OWASP CRS, and add their folder to the configuration.'),
              examples.sets,
            )}
          </div>
        {/if}
      </Section>
    {/snippet}
  </Load>
</div>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Adds an application with the settings of another one. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { cleanDomain, noExtras, type Settings } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Tags from '$lib/components/ui/tags.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { router } from '$lib/router.svelte';
  import { t } from '$lib/i18n';

  /** `base` is the application whose settings are copied. */
  let { base, onclose }: { base: Settings; onclose: () => void } = $props();
  let name = $state('');
  let domains = $state<string[]>([]);
  // svelte-ignore state_referenced_locally
  let upstreams = $state(base.upstreams.map((item) => item.address));
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');

  const send: Send = (step) => {
    const settings: Schemas['AppConfig'] = {
      ...base,
      name: name.trim(),
      domains,
      upstreams: upstreams.map(
        (address) =>
          base.upstreams.find((item) => item.address === address) ?? {
            address,
            weight: 1,
            backup: false,
          },
      ),
      mode: base.mode === 'block' ? 'block' : 'detect',
    };
    const body = { settings, profile: null, ...noExtras(), revision: null, note: '', ...step };
    return ask(api.POST('/api/v1/apps', { body }));
  };

  async function preview(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

{#if plan}
  <Review
    title={t('Add application {value}', { value: name.trim() })}
    {plan}
    {send}
    onclose={() => (plan = undefined)}
    ondone={() => {
      onclose();
      router.go(`/apps/${name.trim()}`);
    }}
  />
{:else}
  <Dialog title={t('Duplicate {name}', { name: base.name })} {onclose}>
    <form onsubmit={preview} class="space-y-4">
      <p class="text-muted-foreground">
        {t('Makes a new application with the same settings. Only what you fill in here is different. Rules that apply only to {name} are not copied.', { name: base.name })}
      </p>
      <Tags
        label={t('Domain')}
        hint={t('What visitors of the new application type in their browser.')}
        required
        placeholder="blog.example.com"
        clean={cleanDomain}
        bind:value={domains}
      />
      <Tags
        label={t('Address of the application')}
        hint={t('Where it really runs, for example 127.0.0.1:3000.')}
        required
        placeholder="127.0.0.1:3000"
        bind:value={upstreams}
      />
      <Field
        label={t('Name in this panel')}
        hint={t('Lowercase letters, numbers, and hyphens. It cannot be changed later.')}
        required
        maxlength={63}
        autocomplete="off"
        bind:value={name}
      />
      {#if error}
        <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
      {/if}
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={onclose}>{t('Cancel')}</Button>
        <Button type="submit" disabled={busy}>{t('Review changes')}</Button>
      </div>
    </form>
  </Dialog>
{/if}

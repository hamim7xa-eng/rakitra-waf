<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W26. The addresses of an API, to approve or only to look at. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import { endpoints, pick } from '$lib/api-list';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Notice from '$lib/components/ui/notice.svelte';

  import { n, t } from '$lib/i18n';

  type Props = {
    name: string;
    document: unknown;
    /** Already in use. */
    approved?: boolean;
    onclose: () => void;
    /** Gets the file with the approved list. Absent when nothing can be changed. */
    onapprove?: (file: string) => void | Promise<void>;
  };
  let { name, document, approved = false, onclose, onapprove }: Props = $props();
  /** So few requests can be someone who was just trying. */
  const RARE = 3;
  const all = $derived(endpoints(document));
  // svelte-ignore state_referenced_locally
  let chosen = $state(endpoints(document).map(({ key }) => key));
  let search = $state('');
  let busy = $state(false);
  let error = $state('');
  const found = $derived(
    all.filter(({ key }) => key.toLowerCase().includes(search.trim().toLowerCase())),
  );
  const addresses = (count: number) => n(count, '1 address', '{count} addresses');

  async function approve(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      // The server checks it. The document can hold anything.
      const body = pick(document, chosen) as never;
      const params = { path: { name } };
      const { path } = await ask(api.POST('/api/v1/apps/{name}/schema/approve', { params, body }));
      await onapprove?.(path);
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={t('Addresses of {name}', { name })} {onclose} drawer>
  <form onsubmit={approve} class="space-y-4">
    <p class="text-muted-foreground">
      {#if approved}
        {t('Only these addresses fit. Everything else is recorded or blocked.')}
        {#if onapprove}{t('Untick an address to take it off the list.')}{/if}
      {:else}
        {t('These addresses answered normally. Untick what does not belong to your API. What you leave out will not fit later.')}
      {/if}
    </p>
    {#if all.length > 8}
      <input
        type="search"
        class="field"
        aria-label={t('Search the addresses')}
        placeholder={t('Search, for example orders')}
        bind:value={search}
      />
    {/if}
    <ul class="divide-y rounded-card border" aria-label={t('Addresses')}>
      {#each found as { key, method, path, requests, fields } (key)}
        <li class="flex items-start gap-3 px-4 py-3">
          {#if onapprove}
            <input
              type="checkbox"
              class="mt-1"
              aria-label="{method} {path}"
              value={key}
              bind:group={chosen}
            />
          {/if}
          <div class="min-w-0 flex-1">
            <p class="font-mono text-[13px]/5 wrap-anywhere">
              <strong class="text-brand">{method}</strong>
              {path}
            </p>
            {#if fields.length}
              <details class="mt-1">
                <summary class="w-fit cursor-pointer text-muted-foreground">
                  {n(fields.length, '1 field', '{count} fields')}
                </summary>
                <ul class="mt-1 space-y-0.5">
                  {#each fields as field, index (index)}
                    <li class="wrap-anywhere">
                      <span class="font-mono text-xs/5">{field.name}</span>
                      <span class="text-muted-foreground"
                        >{field.kind}, {field.place}{field.required ? t(', always needed') : ''}</span
                      >
                    </li>
                  {/each}
                </ul>
              </details>
            {/if}
          </div>
          {#if requests !== undefined}
            <p class={['shrink-0 text-right', requests < RARE ? 'text-warning' : 'text-muted-foreground']}>
              {requests < RARE
                ? n(requests, '⚠ only 1 request', '⚠ only {count} requests')
                : n(requests, '1 request', '{count} requests')}
            </p>
          {/if}
        </li>
      {:else}
        <li class="px-4 py-6 text-center text-muted-foreground">{t('No addresses.')}</li>
      {/each}
    </ul>
    {#if all.some(({ path }) => path.includes('{'))}
      <p class="text-muted-foreground">
        {t('A part between { } can be anything, for example the number of an order.')}
      </p>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    {#if onapprove}
      <div class="flex justify-end">
        <Button
          type="submit"
          disabled={busy || !chosen.length || (approved && chosen.length === all.length)}
        >
          {approved ? t('Keep {count}', { count: addresses(chosen.length) }) : t('Approve {count}', { count: addresses(chosen.length) })}
        </Button>
      </div>
    {/if}
  </form>
</Dialog>

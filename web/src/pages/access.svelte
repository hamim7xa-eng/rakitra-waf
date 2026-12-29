<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W22 -->
<script lang="ts">
  import { kinds, lists, onlyTexts, valueText, type Entry, type Kind } from '$lib/access';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AccessAdd from '$lib/components/access-add.svelte';
  import AccessDatabases from '$lib/components/access-databases.svelte';
  import AccessImpact from '$lib/components/access-impact.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatDate, formatExact, formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';

  const STEP = 100;
  const access = new Resource(() => ask(api.GET('/api/v1/access')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const mayWrite = $derived(session.can('access:write'));
  let kind = $state<Kind>('ip');
  let search = $state('');
  let limit = $state(STEP);
  let adding = $state<'typed' | 'csv'>();
  let chosen = $state<number[]>([]);
  let removal = $state.raw<Schemas['AccessPlan']>();
  let done = $state('');
  let error = $state('');

  const found = $derived(
    (access.data?.entries ?? []).filter(
      (entry) =>
        entry.kind === kind &&
        `${valueText(entry)} ${entry.reason} ${entry.owner} ${entry.app ?? ''}`
          .toLowerCase()
          .includes(search.trim().toLowerCase()),
    ),
  );
  const count = (value: string) =>
    access.data?.entries.filter((entry) => entry.kind === value).length ?? 0;
  const only = $derived(onlyTexts(kind === 'country' ? (access.data?.entries ?? []) : []));
  const DAY = 24 * 3600 * 1000;
  const ready = $derived(
    kind === 'ip' || access.data?.databases.some((database) => database.kind === kind),
  );

  function open(next: Kind) {
    kind = next;
    chosen = [];
    limit = STEP;
  }

  const remove = (dry_run: boolean) => {
    const body = { ids: $state.snapshot(chosen), own_address: null, dry_run };
    return ask(api.POST('/api/v1/access/remove', { body }));
  };

  async function review(ids: number[]) {
    chosen = ids;
    error = done = '';
    try {
      removal = await remove(true);
    } catch (problem) {
      error = message(problem);
    }
  }

  async function finish(text: string) {
    done = text;
    chosen = [];
    await access.refresh();
  }

  const key = (entry: Entry) => entry.id ?? `${entry.app} ${entry.list} ${entry.value}`;
</script>

<Title
  text={t('IPs and countries')}
  about={t('Who may open your applications, whatever they send. A change works right away.')}
>
  {#if mayWrite}
    {#if kind === 'ip'}
      <Button variant="outline" onclick={() => (adding = 'csv')}>{t('Import CSV')}</Button>
    {/if}
    <Button disabled={!ready} onclick={() => (adding = 'typed')}>{kinds[kind].add}</Button>
  {/if}
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={access}>
  {#snippet children(data)}
    <div class="mb-3 flex flex-wrap items-center gap-3">
      <Choice
        label={t('List')}
        options={Object.entries(kinds).map(([value, { label }]) => ({
          value,
          label: count(value) ? `${label} (${formatNumber(count(value))})` : label,
        }))}
        bind:value={() => kind, (value) => open(value as Kind)}
      />
      <input
        type="search"
        class="field w-auto min-w-0 flex-1 basis-56"
        aria-label={t('Search the list')}
        placeholder={t('Search value, reason, or person')}
        bind:value={search}
      />
    </div>
    <p class="mb-4 text-muted-foreground">{kinds[kind].about}</p>
    {#if !ready}
      <Notice kind="warning" class="mb-4">
        {t('First install the database at the bottom of this page.')}
        {kind === 'country'
          ? t('Without it, nobody knows which country an IP belongs to.')
          : t('Without it, nobody knows which network an IP belongs to.')}
      </Notice>
    {/if}
    {#each only as text (text)}
      <Notice kind="warning" class="mb-4">
        <strong>{text}</strong> {t('Everyone else is blocked, also when their country is unknown.')}
      </Notice>
    {/each}
    {#if chosen.length > 1}
      <div class="mb-4 flex items-center gap-4">
        <span>{t('{count} selected', { count: formatNumber(chosen.length) })}</span>
        <Button variant="outline" onclick={() => review(chosen)}>{t('Remove selected')}</Button>
      </div>
    {/if}
    {#if found.length === 0}
      <Card class="py-10 text-center">
        <h2 class="text-base/6 font-semibold">
          {search ? t('Nothing matches your search') : t('This list is empty')}
        </h2>
        {#if !search}
          <p class="mt-1 text-muted-foreground">
            {{
              ip: t('No IP is blocked by hand.'),
              country: t('Visitors from every country can get in.'),
              asn: t('Visitors from every network can get in.'),
            }[kind]}
            {t('The rules still check what everyone sends.')}
          </p>
        {/if}
      </Card>
    {:else}
      <ul class="rounded-card border bg-card" aria-label={kinds[kind].label}>
        {#each found.slice(0, limit) as entry (key(entry))}
          {const list = $derived(lists[entry.list])}
          <li class="flex flex-wrap items-start gap-x-6 gap-y-3 border-t p-4 first:border-t-0 sm:px-5">
            <div class="flex min-w-0 flex-1 basis-64 items-start gap-3">
              {#if mayWrite && entry.id}
                <input
                  type="checkbox"
                  class="mt-1"
                  aria-label={t('Select {entry}', { entry: valueText(entry) })}
                  value={entry.id}
                  bind:group={chosen}
                />
              {/if}
              <div class="min-w-0">
                <p class="flex flex-wrap items-center gap-x-3 gap-y-1">
                  <strong class={['wrap-anywhere', kind === 'ip' && 'font-mono text-[13px]/5']}>
                    {valueText(entry)}
                  </strong>
                  <span class="rounded-full border px-2 text-xs/5 whitespace-nowrap {list?.color}">
                    <span aria-hidden="true">{list?.symbol}</span>
                    {list?.text}
                  </span>
                </p>
                {#if entry.id}
                  <p class="mt-1 wrap-anywhere">{entry.reason}</p>
                  <p class="text-xs/5 wrap-anywhere text-muted-foreground">
                    {entry.app ?? t('All applications')} · {entry.owner}{entry.created
                      ? `, ${formatDate(entry.created)}`
                      : ''}
                  </p>
                {:else}
                  <p class="mt-1 text-muted-foreground">
                    {entry.app ?? t('All applications')} · {t('Written in the configuration file, and can only be changed there.')}
                  </p>
                {/if}
              </div>
            </div>
            {#if entry.id}
              <div class="flex items-center gap-4 max-sm:w-full">
                <div class="mr-auto sm:text-right">
                  <p title={entry.expires ? formatExact(entry.expires) : undefined}>
                    {#if entry.expires}
                      <span class={entry.expires - Date.now() < DAY ? 'text-warning' : ''}>
                        {t('Ends {expires}', { expires: formatAway(entry.expires) })}
                      </span>
                    {:else}{t('Never ends')}{/if}
                  </p>
                  {#if entry.list === 'deny'}
                    <p class="text-muted-foreground">
                      {entry.used
                        ? n(entry.used, 'Blocked 1 request', 'Blocked {count} requests')
                        : t('Blocked nothing yet')}
                    </p>
                  {/if}
                </div>
                {#if mayWrite}
                  <Button
                    variant="outline"
                    aria-label={t('Remove {entry}', { entry: valueText(entry) })}
                    onclick={() => entry.id && review([entry.id])}>{t('Remove')}</Button
                  >
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
      {#if found.length > limit}
        <Button variant="outline" class="mt-4" onclick={() => (limit += STEP)}>
          {t('Show more ({value} left)', { value: formatNumber(found.length - limit) })}
        </Button>
      {/if}
    {/if}
    {#if kind !== 'ip'}
      <AccessDatabases databases={data.databases} onchange={access.refresh} />
    {/if}
  {/snippet}
</Load>
{#if adding}
  <AccessAdd
    {kind}
    apps={apps.data?.map((app) => app.name) ?? []}
    csv={adding === 'csv'}
    onclose={() => (adding = undefined)}
    ondone={finish}
  />
{/if}
{#if removal}
  <Confirm
    title={t('Remove from the list?')}
    action={t('Remove')}
    onclose={() => (removal = undefined)}
    onconfirm={async () => {
      const { entries } = await remove(false);
      await finish(t('Removed from the list: {count}.', { count: formatNumber(entries.length) }));
    }}
  >
    <AccessImpact plan={removal} />
  </Confirm>
{/if}

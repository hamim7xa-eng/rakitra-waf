<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W22 -->
<script lang="ts">
  import { kinds, lists, valueText, type Entry, type Kind } from '$lib/access';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AccessAdd from '$lib/components/access-add.svelte';
  import AccessDatabases from '$lib/components/access-databases.svelte';
  import AccessImpact from '$lib/components/access-impact.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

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
  text="IPs and regions"
  about="Who may open your applications. Checked before the rules, and takes effect immediately."
>
  {#if mayWrite}
    {#if kind === 'ip'}
      <Button variant="outline" onclick={() => (adding = 'csv')}>Import CSV</Button>
    {/if}
    <Button disabled={!ready} onclick={() => (adding = 'typed')}>{kinds[kind].add}</Button>
  {/if}
</Title>
<div class="mb-4 flex flex-wrap gap-2">
  <div role="group" aria-label="List type" class="flex gap-2">
    {#each Object.entries(kinds) as [value, { label }] (value)}
      <Button
        variant={kind === value ? 'primary' : 'outline'}
        aria-pressed={kind === value}
        onclick={() => open(value as Kind)}>{label}</Button
      >
    {/each}
  </div>
  <input
    type="search"
    class="field w-auto flex-1 basis-48"
    aria-label="Search the list"
    placeholder="Search value, reason, or person"
    bind:value={search}
  />
</div>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={access}>
  {#snippet children(data)}
    {#if !ready}
      <Notice kind="warning" class="mb-4">
        Install a GeoIP database below first. Without one, the origin of an IP is unknown.
      </Notice>
    {/if}
    {#if chosen.length > 1}
      <div class="mb-4 flex items-center gap-4">
        <span>{formatNumber(chosen.length)} selected</span>
        <Button variant="outline" onclick={() => review(chosen)}>Delete selected</Button>
      </div>
    {/if}
    {#if found.length === 0}
      <p class="text-muted-foreground">
        {search ? 'Nothing matches your search.' : 'The list is empty, so everyone is allowed.'}
      </p>
    {:else}
      <table class="table">
        <thead>
          <tr>
            <th>{{ ip: 'IP/CIDR', country: 'Country', asn: 'ASN' }[kind]}</th>
            <th>List</th><th>Application</th><th>Reason</th><th>Expires</th><th>Hits</th>
            <th>Action</th>
          </tr>
        </thead>
        <tbody>
          {#each found.slice(0, limit) as entry (key(entry))}
            <tr>
              <td>
                <label class="flex items-start gap-2">
                  {#if mayWrite && entry.id}
                    <input
                      type="checkbox"
                      class="mt-1"
                      aria-label="Select {valueText(entry)}"
                      value={entry.id}
                      bind:group={chosen}
                    />
                  {/if}
                  <strong class={kind === 'ip' ? 'font-mono text-xs/5' : ''}>{valueText(entry)}</strong>
                </label>
              </td>
              <td data-label="List">
                <span class={lists[entry.list]?.color}>
                  <span aria-hidden="true">{lists[entry.list]?.symbol}</span>
                  {lists[entry.list]?.text}
                </span>
              </td>
              <td data-label="Application">{entry.app ?? 'All'}</td>
              {#if entry.id}
                <td data-label="Reason">{entry.reason}<br />by {entry.owner}</td>
                <td data-label="Expires">
                  {entry.expires ? formatTime(entry.expires) : 'Permanent'}
                </td>
                <td data-label="Hits">{entry.list === 'deny' ? formatNumber(entry.used ?? 0) : '-'}</td>
                <td>
                  {#if mayWrite}
                    <Button
                      variant="outline"
                      aria-label="Delete {valueText(entry)}"
                      onclick={() => entry.id && review([entry.id])}>Delete</Button
                    >
                  {/if}
                </td>
              {:else}
                <td colspan="4" class="text-muted-foreground">
                  Written in the configuration file, and can only be changed there.
                </td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
      {#if found.length > limit}
        <Button variant="outline" class="mt-4" onclick={() => (limit += STEP)}>
          Show more ({formatNumber(found.length - limit)} left)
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
    title="Remove from the list"
    action="Delete"
    onclose={() => (removal = undefined)}
    onconfirm={async () => {
      const { entries } = await remove(false);
      await finish(`Entries deleted: ${formatNumber(entries.length)}.`);
    }}
  >
    <AccessImpact plan={removal} />
  </Confirm>
{/if}

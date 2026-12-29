<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W14 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { countries } from '$lib/access';
  import Ban from '@lucide/svelte/icons/ban';
  import Flag from '@lucide/svelte/icons/flag';
  import Search from '@lucide/svelte/icons/search';
  import AccessAdd from '$lib/components/access-add.svelte';
  import EventDetail from '$lib/components/event-detail.svelte';
  import ExportLink from '$lib/components/export-link.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { placeText, settingOf } from '$lib/events';
  import { incidentPath } from '$lib/incidents';
  import { formatAway, formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { categoryNames, countryName } from '$lib/statistics';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

  /** From links in the statistics, see `eventsPath`. */
  const asked = new URLSearchParams(location.hash.slice(1));
  const periods = [
    { value: '1', label: t('1 hour') },
    { value: '24', label: t('24 hours') },
    { value: '168', label: t('7 days') },
    { value: '720', label: t('30 days') },
  ];
  const wanted = Number(asked.get('hours') ?? 24);

  let action = $state(asked.get('action') ?? '');
  let category = $state(asked.get('category') ?? '');
  let country = $state(asked.get('country') ?? '');
  let app = $state(asked.get('app') ?? '');
  let text = $state(asked.get('client') ?? asked.get('rule') ?? '');
  let incident = $state(asked.get('incident') ?? '');
  let hours = $state(periods.find(({ value }) => Number(value) >= wanted)?.value ?? '720');
  let limit = $state(50);
  let live = $state(false);
  let open = $state('');
  let refusing = $state(false);
  let done = $state('');

  const titles = new RuleTitles();
  const filtered = $derived(Boolean(action || category || country || app || incident || text.trim()));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  const events = new Resource(() =>
    ask(
      api.POST('/api/v1/events/search', {
        body: {
          action: action || null,
          app: app || null,
          category: category || null,
          // An IP address, or otherwise the id of a rule.
          client: /[.:]/.test(text) ? text.trim() : null,
          country: country || null,
          incident: incident || null,
          rule: text.trim() && !/[.:]/.test(text) ? text.trim() : null,
          since_hours: Number(hours),
          after: null,
          limit,
        },
      }),
    ),
  );

  $effect(() => {
    if (!live) return;
    // Rows must not move while someone reads further down.
    const timer = setInterval(() => scrollY < 200 && !open && events.refresh(), 3000);
    return () => clearInterval(timer);
  });

  function search(event?: SubmitEvent) {
    event?.preventDefault();
    done = '';
    if (/^inc-/i.test(text.trim())) {
      router.go(incidentPath(text.trim()));
      return;
    }
    if (/^rkt-/i.test(text.trim())) {
      open = text.trim();
      text = '';
      return;
    }
    limit = 50;
    void events.refresh();
  }

  function clear() {
    action = category = country = app = text = incident = '';
    search();
  }
</script>

<Title text={t('Events')} about={t('Requests that looked like an attack. Select one to see why, and what was sent.')}>
  <ExportLink
    path="/api/v1/events/export"
    query={{
      action,
      app,
      category,
      client: /[.:]/.test(text) ? text.trim() : null,
      country,
      incident,
      rule: /[.:]/.test(text) ? null : text.trim(),
      since_hours: hours,
    }}
  />
</Title>
<form onsubmit={search} class="mb-4 space-y-3">
  <div class="flex flex-wrap items-center gap-3">
    <div class="relative min-w-0 flex-1 basis-64">
      <Search
        class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
      />
      <input
        type="search"
        class="field pl-9"
        aria-label={t('Search events')}
        placeholder={t('Block ID, IP address, or rule, then Enter')}
        autocapitalize="off"
        spellcheck="false"
        bind:value={text}
      />
    </div>
    <Choice label={t('Time')} options={periods} bind:value={hours} onchange={() => search()} />
    <Choice
      label={t('Result')}
      options={[
        { value: '', label: t('All') },
        { value: 'blocked', label: t('Blocked') },
        { value: 'flagged', label: t('Let through') },
      ]}
      bind:value={action}
      onchange={() => search()}
    />
  </div>
  <div class="flex flex-wrap items-center gap-3">
    <select
      class="field w-auto max-w-full"
      aria-label={t('Kind of attack')}
      bind:value={category}
      onchange={() => search()}
    >
      <option value="">{t('All kinds of attacks')}</option>
      {#each Object.entries(categoryNames) as [name, label] (name)}
        <option value={name}>{label}</option>
      {/each}
    </select>
    <select
      class="field w-auto max-w-full"
      aria-label={t('Country')}
      bind:value={country}
      onchange={() => search()}
    >
      <option value="">{t('All countries')}</option>
      {#each countries as { code, name } (code)}<option value={code}>{name}</option>{/each}
    </select>
    <select
      class="field w-auto max-w-full"
      aria-label={t('Application')}
      bind:value={app}
      onchange={() => search()}
    >
      <option value="">{t('All applications')}</option>
      <!-- The list is loaded later than a chosen application is shown. -->
      {#if app && !apps.data}<option>{app}</option>{/if}
      {#each apps.data ?? [] as item (item.name)}<option>{item.name}</option>{/each}
    </select>
    {#if filtered}
      <Button variant="ghost" onclick={clear}>{t('Clear filters')}</Button>
    {/if}
    <div class="ml-auto"><Switch label={t('Update live')} bind:checked={live} /></div>
  </div>
</form>
{#if incident}
  <p class="mb-4 rounded-card border bg-card p-4">
    <Say text={t('Only events of <link>{incident}</link>')} values={{ incident }}>
      {#snippet link(text: string)}<a href={incidentPath(incident)} class="link font-mono" onclick={router.follow}>{text}</a>{/snippet}
    </Say>
  </p>
{/if}
{#if done}
  <Notice kind="success" class="mb-4">
    {done}
    <a href="/protection/access" class="link" onclick={router.follow}>{t('See the list')}</a>
  </Notice>
{:else if country && session.can('access:write')}
  <div class="mb-4 flex flex-wrap items-center gap-3 rounded-card border bg-card p-4">
    <p class="min-w-0 flex-1 basis-60">
      <strong>{t('Too many attacks from {country}?', { country: countryName(country) })}</strong>
      <span class="text-muted-foreground">
        {t('You can refuse all its visitors. You see what that would do before it takes effect.')}
      </span>
    </p>
    <Button variant="outline" onclick={() => (refusing = true)}>{t('Block this country')}</Button>
  </div>
{/if}
<Load resource={events}>
  {#snippet children(list)}
    {#if list.length === 0}
      <Card class="py-12 text-center">
        <h2 class="text-section-title font-semibold">{t('Nothing found')}</h2>
        <p class="mt-1 text-muted-foreground">
          {filtered
            ? t('No event fits all of these filters.')
            : t('No request looked like an attack in this time.')}
        </p>
      </Card>
    {:else}
      <ul class="divide-y overflow-hidden rounded-card border bg-card" aria-label={t('Events')}>
        {#each list as event (event.number)}
          {const blocked = $derived(event.action === 'blocked')}
          {const Icon = $derived(blocked ? Ban : Flag)}
          <li
            class="relative grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-4 gap-y-1 px-4 py-3 transition-colors hover:bg-background md:grid-cols-[auto_minmax(0,1fr)_11rem_8rem]"
          >
            <span
              class={[
                'grid size-9 place-items-center rounded-full',
                blocked ? 'bg-danger/10 text-danger' : 'bg-warning/10 text-warning',
              ]}><Icon class="size-4" /></span
            >
            <div class="min-w-0">
              <p>
                <!-- The whole row can be selected. -->
                <button
                  type="button"
                  class="text-left font-semibold after:absolute after:inset-0"
                  onclick={() => (open = event.id)}
                >
                  {event.rules.length
                    ? titles.all(event.rules.map((hit) => hit.rule))
                    : t('Could not be checked')}
                  <span class="sr-only">, {event.id}</span>
                </button>
                <span class={blocked ? 'text-danger' : 'text-warning'}>
                  · {blocked ? t('Blocked') : t('Let through')}
                </span>
              </p>
              <p class="truncate text-muted-foreground" title={event.path}>
                <span class="font-mono text-xs/4 text-foreground">{event.method} {event.path}</span>
                · {event.app}{event.rules[0] && !settingOf(event.rules[0].rule, event.app)
                  ? t(', in {place}', { place: placeText(event.rules[0].location) })
                  : ''}
              </p>
            </div>
            <p class="min-w-0 max-md:col-start-2">
              <span class="block truncate">
                {event.country ? countryName(event.country) : t('Unknown country')}
              </span>
              <span class="font-mono text-xs/4 text-muted-foreground">{event.client ?? '-'}</span>
            </p>
            <time
              class="text-muted-foreground max-md:col-start-2 md:text-right"
              datetime={new Date(event.time).toISOString()}
              title={formatExact(event.time)}>{formatAway(event.time)}</time
            >
          </li>
        {/each}
      </ul>
    {/if}
    {#if list.length >= limit && limit < 1000}
      <Button
        variant="outline"
        class="mt-4"
        onclick={() => {
          limit = Math.min(limit * 2, 1000);
          void events.refresh();
        }}>{t('Show more')}</Button
      >
    {/if}
  {/snippet}
</Load>
{#if refusing}
  <AccessAdd
    kind="country"
    apps={(apps.data ?? []).map((item) => item.name)}
    start={{ app, values: [country], reason: t('Attacks from {country}', { country: countryName(country) }) }}
    onclose={() => (refusing = false)}
    ondone={(text) => (done = text)}
  />
{/if}
{#if open}
  <EventDetail
    id={open}
    {titles}
    onclose={() => (open = '')}
    onclient={(ip) => {
      open = '';
      clear();
      text = ip;
      hours = '720';
      search();
    }}
  />
{/if}

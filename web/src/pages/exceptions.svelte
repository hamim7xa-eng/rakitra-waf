<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W17, the list -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { placeText } from '$lib/events';
  import { formatAway, formatDate, formatExact, formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

  type Item = Schemas['Exception'];
  const DAY = 24 * 3600 * 1000;

  const titles = new RuleTitles();
  const exceptions = new Resource(() => ask(api.GET('/api/v1/exceptions')));
  let part = $state('active');
  let search = $state('');
  let asking = $state.raw<{ item: Item; action: 'extend' | 'end' }>();
  let days = $state('30');
  let done = $state('');
  let open = $state('');

  const all = $derived(exceptions.data ?? []);
  const active = $derived(all.filter((item) => item.state === 'active'));
  const shown = $derived(
    all
      .filter((item) => (item.state === 'active') === (part === 'active'))
      .filter((item) =>
        [item.app, item.path, item.location, item.reason, item.owner, ...item.rules.map(titles.of)]
          .join(' ')
          .toLowerCase()
          .includes(search.trim().toLowerCase()),
      )
      // What ends first needs a decision first. Of the past, the newest comes first.
      .sort((a, b) => (part === 'active' ? a.expires - b.expires : b.expires - a.expires)),
  );

  const soon = (item: Item) => item.expires - Date.now() < 3 * DAY;
  const unused = (item: Item) => !item.used && Date.now() - item.created > 7 * DAY;
  /** Part of its time that is over. */
  const passed = (item: Item) =>
    Math.min(1, Math.max(0, (Date.now() - item.created) / (item.expires - item.created)));

  async function change() {
    if (!asking) return;
    const { item, action } = asking;
    const params = { path: { id: item.id } };
    if (action === 'extend') {
      const body = { expires_hours: Number(days) * 24 };
      await ask(api.POST('/api/v1/exceptions/{id}/extend', { params, body }));
      done = t('It now gets through for {days} more days.', { days });
    } else {
      await ask(api.POST('/api/v1/exceptions/{id}/revoke', { params }));
      done = t('The exception ended. This value is checked again.');
    }
    await exceptions.refresh();
  }

  function notChecked(item: Item, running: boolean, many: boolean) {
    const values = {
      rules: titles.all(item.rules),
      place: item.location ? placeText(item.location) : t('the whole request'),
    };
    if (many) {
      return running
        ? t('{rules} are not checked in {place}', values)
        : t('{rules} were not checked in {place}', values);
    }
    return running
      ? t('{rules} is not checked in {place}', values)
      : t('{rules} was not checked in {place}', values);
  }
</script>

{#snippet label(text: string, color: string)}
  <span class="rounded-full border px-2 text-xs/5 whitespace-nowrap {color}">{text}</span>
{/snippet}

<Title
  text={t('Exceptions')}
  about={t('What you decided to let through, because it was blocked by mistake. Each one covers a single value on a single page, and ends by itself.')}
/>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
<Load resource={exceptions}>
  {#snippet children()}
    {#if all.length === 0}
      <Card class="py-12 text-center">
        <h2 class="text-section-title font-semibold">{t('No exceptions yet')}</h2>
        <p class="mx-auto mt-2 max-w-md text-muted-foreground">
          {t('Every rule checks everything. When a real visitor is blocked, open that event and choose “Yes, let it through”.')}
        </p>
        <Button class="mt-4" onclick={() => router.go('/activity/false-positive')}>
          {t('See possible mistakes')}
        </Button>
      </Card>
    {:else}
      <div class="mb-4 flex flex-wrap items-center gap-3">
        <Choice
          label={t('State')}
          options={[
            { value: 'active', label: t('Active ({count})', { count: active.length }) },
            { value: 'ended', label: t('Ended ({value})', { value: all.length - active.length }) },
          ]}
          bind:value={part}
        />
        <input
          type="search"
          class="field w-auto min-w-0 flex-1 basis-56"
          aria-label={t('Search exceptions')}
          placeholder={t('Search page, field, reason, or person')}
          bind:value={search}
        />
      </div>
      <ul class="space-y-3">
        {#each shown as item (item.id)}
          {const running = $derived(item.state === 'active')}
          {const many = $derived(new Set(item.rules.map(titles.of)).size > 1)}
          <li>
            <Card class="grid gap-x-8 gap-y-4 md:grid-cols-[minmax(0,1fr)_15rem]">
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <h2 class="text-base/6 font-semibold wrap-anywhere">
                    {notChecked(item, running, many)}
                  </h2>
                  {#if running && soon(item)}{@render label(t('Ends soon'), 'text-warning')}{/if}
                  {#if running && unused(item)}{@render label(t('Not used'), 'text-info')}{/if}
                  {#if running && !item.location}{@render label(t('Broad'), 'text-warning')}{/if}
                </div>
                <p class="mt-1 wrap-anywhere text-muted-foreground">
                  <span class="font-mono text-xs/4">{item.methods.join(', ')} {item.path}</span>
                  · {item.app}
                </p>
                <p class="mt-3 wrap-anywhere">“{item.reason}”</p>
                <p class="mt-1 text-xs/4 text-muted-foreground">
                  {item.owner}, {formatDate(item.created)}
                  {#if item.event && session.can('events:read')}
                    · <button type="button" class="link" onclick={() => (open = item.event ?? '')}>
                      {t('See the request')}
                    </button>
                  {/if}
                </p>
              </div>
              <div class="flex flex-col gap-3 md:border-l md:pl-6">
                <div>
                  {#if running}
                    <p title={formatExact(item.expires)}>
                      <Say text={t('Ends <b>{time}</b>')} values={{ time: formatAway(item.expires) }} />
                    </p>
                    <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-border/60" aria-hidden="true">
                      <div
                        class={['h-full rounded-full', soon(item) ? 'bg-warning' : 'bg-success']}
                        style:width="{(1 - passed(item)) * 100}%"
                      ></div>
                    </div>
                  {:else}
                    <p>
                      {item.state === 'revoked' ? t('Ended early by someone') : t('Ended {expires}', { expires: formatAway(item.expires) })}
                    </p>
                  {/if}
                </div>
                <p class="text-muted-foreground">
                  {#if item.used}
                    {item.last_used
                      ? n(item.used, 'Let 1 request through, last {time}', 'Let {count} requests through, last {time}', { time: formatAway(item.last_used) })
                      : n(item.used, 'Let 1 request through', 'Let {count} requests through')}
                  {:else if running && unused(item)}
                    {t('Never needed so far. You can probably end it.')}
                  {:else}
                    {running ? t('Not needed yet') : t('Was never needed')}
                  {/if}
                </p>
                {#if running && session.can('exceptions:write')}
                  <div class="mt-auto flex flex-wrap gap-2">
                    <Button variant="outline" onclick={() => (asking = { item, action: 'extend' })}>
                      {t('More time')}
                    </Button>
                    <Button variant="ghost" onclick={() => (asking = { item, action: 'end' })}>
                      {t('End now')}
                    </Button>
                  </div>
                {/if}
              </div>
            </Card>
          </li>
        {:else}
          <li>
            <Card class="py-10 text-center text-muted-foreground">
              {search
                ? t('Nothing matches your search.')
                : part === 'active'
                  ? t('No active exceptions, so every rule checks everything.')
                  : t('Nothing has ended yet.')}
            </Card>
          </li>
        {/each}
      </ul>
    {/if}
  {/snippet}
</Load>

{#if open}<EventDetail id={open} {titles} onclose={() => (open = '')} />{/if}
{#if asking}
  <Confirm
    title={asking.action === 'extend' ? t('Give it more time') : t('End this exception now?')}
    action={asking.action === 'extend' ? t('Save') : t('End now')}
    onclose={() => (asking = undefined)}
    onconfirm={change}
  >
    {#if asking.action === 'extend'}
      <p class="text-muted-foreground">{t('Counted from today, and not from the old end.')}</p>
      <div class="flex">
        <Choice
          label={t('For how long?')}
          options={['7', '30', '90'].map((value) => ({ value, label: n(Number(value), '1 day', '{count} days') }))}
          bind:value={days}
        />
      </div>
    {:else}
      <p>
        <Say
          text={t('{rules} will be checked again in {place} on <code>{path}</code>.')}
          values={{
            rules: titles.all(asking.item.rules),
            place: asking.item.location ? placeText(asking.item.location) : t('the whole request'),
            path: asking.item.path,
          }}
        />
        {#if asking.item.used}
          {t('Requests like the {used} that it let through can be blocked again.', { used: formatNumber(asking.item.used) })}
        {/if}
      </p>
    {/if}
  </Confirm>
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W33 -->
<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Terminal from '@lucide/svelte/icons/terminal';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Once from '$lib/components/once.svelte';
  import Snippet from '$lib/components/snippet.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatDate, formatExact } from '$lib/format';
  import {
    appAreas,
    describe,
    levels,
    scopesOf,
    serverAreas,
    type Area,
    type Level,
  } from '$lib/permissions';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';

  type Token = Schemas['ApiToken'];
  const DAY = 24 * 3600 * 1000;
  const tokens = new Resource(() => ask(api.GET('/api/v1/tokens')));
  const apps = new Resource(() => ask(api.GET('/api/v1/apps')));
  let adding = $state(false);
  let name = $state('');
  let chosen = $state<Record<string, Level>>({});
  let reach = $state('all');
  let some = $state<string[]>([]);
  let days = $state('90');
  let error = $state('');
  let created = $state('');
  let revoking = $state.raw<Token>();

  // The rest of the server is not about one application, so the two cannot be combined.
  const areas = $derived(reach === 'some' ? appAreas : [...appAreas, ...serverAreas]);
  const scopes = $derived(areas.flatMap((area) => scopesOf(area, chosen[area.label] ?? 'none')));

  function open() {
    name = error = '';
    chosen = {};
    reach = 'all';
    some = [];
    days = '90';
    adding = true;
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      const body = {
        name,
        scopes,
        apps: reach === 'some' ? some : [],
        expires_days: Number(days),
      };
      created = (await ask(api.POST('/api/v1/tokens', { body }))).token;
      adding = false;
      await tokens.refresh();
    } catch (problem) {
      error = message(problem);
    }
  }

  async function revoke() {
    if (!revoking) return;
    await ask(api.POST('/api/v1/tokens/{id}/revoke', { params: { path: { id: revoking.id } } }));
    await tokens.refresh();
  }

  const example =
    `curl -H "Authorization: Bearer YOUR-TOKEN" \\\n  ${location.origin}/api/v1/apps`;
</script>

<Title
  text={t('API tokens')}
  about={t('A token is a password for a program, for example a script that blocks an IP or a report that reads events. Give each program its own, with only what it needs.')}
>
  <Button onclick={open}>{t('Create token')}</Button>
</Title>
<Load resource={tokens}>
  {#snippet children(list)}
    {const active = $derived(list.filter((token) => token.state === 'active'))}
    {const old = $derived(list.filter((token) => token.state !== 'active'))}
    <div class="space-y-4">
      {#if active.length}
        <ul class="rounded-card border bg-card" aria-label={t('Tokens in use')}>
          {#each active as token (token.id)}{@render row(token)}{/each}
        </ul>
      {:else}
        <Card class="py-10 text-center">
          <h2 class="text-base/6 font-semibold">{t('No program has access')}</h2>
          <p class="mx-auto mt-1 max-w-prose text-muted-foreground">
            {t('You only need a token when another program has to talk to this server. People use their own account.')}
          </p>
        </Card>
      {/if}
      {#if old.length}
        <details class="group rounded-card border bg-card">
          <summary class="flex cursor-pointer list-none items-center gap-3 px-5 py-4 font-semibold">
            <span class="flex-1">{t('Tokens that no longer work ({count})', { count: old.length })}</span>
            <ChevronDown
              class="size-5 text-muted-foreground transition-transform group-open:rotate-180"
              aria-hidden="true"
            />
          </summary>
          <ul class="border-t">
            {#each old as token (token.id)}{@render row(token)}{/each}
          </ul>
        </details>
      {/if}
      <Section
        icon={Terminal}
        title={t('How a program uses it')}
        about={t('It sends the token with every request, in the Authorization header. This example lists your applications.')}
      >
        <Snippet text={example} />
      </Section>
    </div>
  {/snippet}
</Load>

{#snippet row(token: Token)}
  <li class="flex flex-wrap items-start gap-x-6 gap-y-3 border-t p-5 first:border-t-0">
    <div class="min-w-0 flex-2 basis-72">
      <p class="font-semibold wrap-anywhere">{token.name}</p>
      <ul class="mt-1.5 flex flex-wrap gap-1.5" aria-label={t('May use')}>
        {#each describe(token.scopes) as text (text)}
          <li class="rounded-md bg-border/60 px-2 text-xs/6">{text}</li>
        {/each}
      </ul>
      <p class="mt-1.5 text-muted-foreground wrap-anywhere">
        {token.apps.length ? t('Only {apps}', { apps: token.apps.join(', ') }) : t('All applications')} · {t('made by {person}, {date}', { person: token.creator, date: formatDate(token.created) })}
      </p>
    </div>
    <div class="min-w-0 flex-1 basis-48">
      {#if token.state === 'active'}
        <p class={token.expires - Date.now() < 14 * DAY ? 'font-semibold text-warning' : ''}>
          {t('Stops working {expires}', { expires: formatAway(token.expires) })}
        </p>
      {:else}
        <Badge name={badge(token.state)} />
      {/if}
      <p
        class="text-muted-foreground"
        title={token.last_used ? formatExact(token.last_used) : undefined}
      >
        {token.last_used ? t('Last used {last_used}', { last_used: formatAway(token.last_used) }) : t('Never used')}
      </p>
    </div>
    {#if token.state === 'active'}
      <Button
        variant="outline"
        aria-label={t('Withdraw {name}', { name: token.name })}
        onclick={() => (revoking = token)}>{t('Withdraw')}</Button
      >
    {/if}
  </li>
{/snippet}

{#snippet choices(title: string, list: Area[])}
  <fieldset>
    <legend class="font-semibold">{title}</legend>
    <ul class="mt-2 divide-y rounded-card border">
      {#each list as area (area.label)}
        <li class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
          <div class="min-w-0 flex-1 basis-52">
            <p class="font-semibold">{area.label}</p>
            <p class="text-muted-foreground">{area.text}</p>
          </div>
          <Choice
            label={area.label}
            options={levels(area)}
            bind:value={() => chosen[area.label] ?? 'none', (level) => (chosen[area.label] = level)}
          />
        </li>
      {/each}
    </ul>
  </fieldset>
{/snippet}

{#if adding}
  <Dialog title={t('Create a token')} onclose={() => (adding = false)} drawer>
    <form onsubmit={add} class="space-y-6">
      <Field
        label={t('Which program is it for?')}
        hint={t('The name shows up in the audit log.')}
        placeholder={t('Weekly report')}
        required
        bind:value={name}
      />
      {#if apps.data?.length}
        <div class="space-y-3">
          <p class="font-semibold" aria-hidden="true">{t('For which applications?')}</p>
          <div class="w-fit">
            <Choice
              label={t('For which applications?')}
              options={[
                { value: 'all', label: t('All of them') },
                { value: 'some', label: t('Only some') },
              ]}
              bind:value={reach}
            />
          </div>
          {#if reach === 'some'}
            <div class="flex flex-wrap gap-x-5 gap-y-2">
              {#each apps.data as app (app.name)}
                <label class="flex items-center gap-2">
                  <input type="checkbox" value={app.name} bind:group={some} />
                  {app.name}
                </label>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      {@render choices(t('What may it do?'), appAreas)}
      {#if reach === 'all'}
        {@render choices(t('For the whole server'), serverAreas)}
      {:else}
        <p class="text-muted-foreground">
          {t('Settings of the whole server are left out, because this token is only for some applications.')}
        </p>
      {/if}
      {#if chosen['Configuration'] === 'change' && reach === 'all'}
        <Notice kind="warning">
          {t('With this, the program can change every setting, and also turn the protection off.')}
        </Notice>
      {/if}
      <div class="space-y-2">
        <p class="font-semibold" aria-hidden="true">{t('How long should it work?')}</p>
        <div class="w-fit">
          <Choice
            label={t('How long should it work?')}
            options={[
              { value: '7', label: t('1 week') },
              { value: '30', label: t('1 month') },
              { value: '90', label: t('3 months') },
              { value: '365', label: t('1 year') },
            ]}
            bind:value={days}
          />
        </div>
        <p class="text-muted-foreground">
          {t('Until {value}. Then you create a new one.', { value: formatDate(Date.now() + Number(days) * DAY) })}
        </p>
      </div>
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <div class="flex flex-wrap items-center justify-end gap-3">
        {#if scopes.length === 0}
          <p class="text-muted-foreground">{t('Choose at least one thing it may do.')}</p>
        {/if}
        <Button
          type="submit"
          disabled={scopes.length === 0 || (reach === 'some' && some.length === 0)}
        >
          {t('Create token')}
        </Button>
      </div>
    </form>
  </Dialog>
{/if}
{#if created}
  <Once
    title={t('Your new token')}
    secret={created}
    about={t('It is shown only once. Put it in the settings of the program now, and do not share it.')}
    onclose={() => (created = '')}
  />
{/if}
{#if revoking}
  <Confirm
    title={t('Withdraw {name}?', { name: revoking.name })}
    action={t('Withdraw')}
    name={revoking.name}
    onclose={() => (revoking = undefined)}
    onconfirm={revoke}
  >
    <p>{t('The program that uses it loses access right away. This cannot be undone, but you can create a new token.')}</p>
  </Confirm>
{/if}

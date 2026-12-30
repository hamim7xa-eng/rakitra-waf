<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W37 -->
<script lang="ts">
  import { api, ask, type Schemas } from '$lib/api/client';
  import { actionText, areas, interfaceText } from '$lib/audit';
  import Avatar from '$lib/components/avatar.svelte';
  import ExportLink from '$lib/components/export-link.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatDate, formatExact, formatHour } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  let actor = $state('');
  let action = $state('');
  let hours = $state('');
  let limit = $state(50);
  const since = $derived(hours ? Number(hours) : null);
  const entries = new Resource(() =>
    ask(
      api.POST('/api/v1/audit/search', {
        body: {
          actor: actor.trim() || null,
          action: action || null,
          since_hours: since,
          before: null,
          limit,
        },
      }),
    ),
  );

  function search(event?: SubmitEvent) {
    event?.preventDefault();
    limit = 50;
    void entries.refresh();
  }

  /** Causes are texts of the server, and also hold names and addresses. */
  const detail = (text: string) => text.split('\n').map((line) => said(line)).join('\n');
  const today = formatDate(Date.now());
  const yesterday = formatDate(Date.now() - 24 * 3600 * 1000);

  /** The entries come newest first, so those of a day are together. */
  function days(list: Schemas['AuditEntry'][]) {
    const found = new Map<string, Schemas['AuditEntry'][]>();
    for (const entry of list) {
      const day = formatDate(entry.time);
      found.set(day, [...(found.get(day) ?? []), entry]);
    }
    return [...found];
  }
  const dayText = (day: string) =>
    day === today ? t('Today') : day === yesterday ? t('Yesterday') : day;
</script>

<Title
  text={t('Audit log')}
  about={t('Who did what, and when. Nobody can change it, not even an admin.')}
>
  <ExportLink
    path="/api/v1/audit/export"
    query={{ actor: actor.trim(), action, since_hours: since }}
  />
</Title>
<form onsubmit={search} class="mb-6 flex flex-wrap items-end gap-3">
  <Field label={t('What')} class="w-56 max-sm:w-full">
    {#snippet control(id)}
      <select {id} class="field" bind:value={action} onchange={() => search()}>
        {#each Object.entries(areas) as [value, label] (value)}<option {value}>{label}</option>{/each}
      </select>
    {/snippet}
  </Field>
  <Field
    label={t('Who')}
    class="min-w-0 flex-1 basis-56"
    placeholder={t('Email or name of a token')}
    bind:value={actor}
    onchange={() => search()}
  />
  <Choice
    label={t('When')}
    options={[
      { value: '24', label: t('24 hours') },
      { value: '168', label: t('7 days') },
      { value: '720', label: t('30 days') },
      { value: '', label: t('All') },
    ]}
    bind:value={hours}
    onchange={() => search()}
  />
  <Button type="submit" variant="outline">{t('Search')}</Button>
</form>
<Load resource={entries}>
  {#snippet children(list)}
    {#if list.length === 0}
      <Card class="py-10 text-center">
        <h2 class="text-base/6 font-semibold">{t('Nothing found')}</h2>
        <p class="mt-1 text-muted-foreground">{t('Try a longer time, or another person or subject.')}</p>
      </Card>
    {/if}
    <div class="space-y-6">
      {#each days(list) as [day, items] (day)}
        <section aria-label={dayText(day)}>
          <h2 class="mb-2 font-semibold text-muted-foreground">{dayText(day)}</h2>
          <ul class="rounded-card border bg-card">
            {#each items as entry (entry.number)}
              <li class="flex items-start gap-3 border-t px-4 py-3 first:border-t-0 sm:px-5">
                <span class="max-sm:hidden"><Avatar name={entry.actor} dim={entry.interface === 'system'} /></span>
                <div class="min-w-0 flex-1">
                  <p class="wrap-anywhere">
                    <strong>{entry.interface === 'system' ? t('The server') : entry.actor}</strong>
                    {actionText(entry.action, entry.result)}{#if entry.object && entry.object !== '*' && entry.object !== entry.actor}:
                      <strong>{entry.object === 'first admin' ? said(entry.object) : entry.object}</strong>{/if}
                  </p>
                  {#if entry.result === 'refused'}
                    <p class="wrap-anywhere text-warning">
                      ✕ {entry.action === 'login' ? t('Refused') : t('Did not work')}{entry.detail ? `: ${detail(entry.detail)}` : ''}
                    </p>
                  {:else if entry.result === 'denied'}
                    <p class="wrap-anywhere text-danger">
                      {t('⊘ Not allowed')}{entry.detail ? `: ${detail(entry.detail)}` : ''}
                    </p>
                  {:else if entry.detail}
                    <p class="wrap-anywhere whitespace-pre-line text-muted-foreground">{detail(entry.detail)}</p>
                  {/if}
                  {#if entry.interface !== 'system'}
                    <p class="text-xs/5 wrap-anywhere text-muted-foreground">
                      {interfaceText(entry.interface)}{entry.address === 'local'
                        ? t(', on this server')
                        : t(', from {address}', { address: entry.address })}
                    </p>
                  {/if}
                </div>
                <time
                  class="shrink-0 text-muted-foreground tabular-nums"
                  datetime={new Date(entry.time).toISOString()}
                  title={formatExact(entry.time)}>{formatHour(entry.time)}</time
                >
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
    {#if list.length >= limit && limit < 1000}
      <Button
        variant="outline"
        class="mt-4"
        onclick={() => {
          limit = Math.min(limit * 2, 1000);
          void entries.refresh();
        }}>{t('Show more')}</Button
      >
    {/if}
  {/snippet}
</Load>

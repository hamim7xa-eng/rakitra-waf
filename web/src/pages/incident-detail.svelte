<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W15b -->
<script lang="ts">
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import { advisor } from '$lib/advisor.svelte';
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import { chat } from '$lib/chat.svelte';
  import AccessAdd from '$lib/components/access-add.svelte';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatExact } from '$lib/format';
  import { languages, n, reportLanguage, t } from '$lib/i18n';
  import { chain, counted, reportPath, stageName } from '$lib/incidents';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { countryName, eventsPath } from '$lib/statistics';

  const id = decodeURIComponent(router.path.split('/')[3] ?? '');
  const detail = new Resource(() => ask(api.GET('/api/v1/incidents/{id}', { params: { path: { id } } })));
  const formats = [
    { id: 'pdf', name: 'PDF' },
    { id: 'html', name: 'HTML' },
    { id: 'md', name: 'Markdown' },
  ];
  let open = $state('');
  let refusing = $state(false);
  let done = $state('');
  void advisor.load();

  /** Only a text to begin with. The person still sends it. */
  function askAbout() {
    chat.start(t('What happened in {id}?', { id }));
    router.go('/chat');
  }
  const reportLanguageName = languages.find(({ code }) => code === reportLanguage())?.name;
</script>

<a href="/activity/incidents" class="link mb-3 inline-block" onclick={router.follow}>{t('← All incidents')}</a>
<Title text={t('Incident {id}', { id })} about={t('What one visitor did, in the order in which it happened.')} />
<Load resource={detail}>
  {#snippet children({ incident, steps, left_out })}
    <div class="space-y-6">
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      <Card class="space-y-4">
        <p class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <Badge name={badge(incident.level)} />
          <strong>{counted(incident)}</strong>
          <span class="text-muted-foreground">
            {[...new Set([incident.first, incident.last].map(formatExact))].join(' to ')}
          </span>
        </p>
        <p>
          <span class="font-mono break-all">{incident.client}</span>
          <span class="text-muted-foreground">
            {[
              incident.country && countryName(incident.country),
              incident.asn && `AS${incident.asn}`,
              incident.apps.join(', '),
            ]
              .filter(Boolean)
              .map((part) => `· ${part}`)
              .join(' ')}
          </span>
        </p>
        <div class="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onclick={() => router.go(eventsPath({ incident: incident.id, hours: 720 }))}
          >
            {t('All events')}
          </Button>
          {#if session.can('access:write')}
            <Button variant="outline" onclick={() => (refusing = true)}>{t('Block this visitor')}</Button>
          {/if}
          {#if advisor.state?.chat.on && advisor.state.chat.may_chat}
            <Button variant="outline" onclick={askAbout}>
              <Sparkles class="size-4 text-brand" aria-hidden="true" />{t('Ask about this')}
            </Button>
          {/if}
        </div>
      </Card>

      <section>
        <h2 class="mb-3 text-section-title font-semibold">{t('How far it went')}</h2>
        <ol class="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
          {#each chain as { id: stage, name }, index (stage)}
            {const seen = $derived(incident.stages.find((item) => item.stage === stage))}
            <li
              class={[
                'rounded-card border p-4',
                !seen && 'border-dashed text-muted-foreground',
                seen && (seen.not_blocked ? 'border-danger bg-danger/5' : 'bg-card'),
              ]}
            >
              <p class="font-semibold">{index + 1}. {name}</p>
              <p class={['mt-1', seen?.not_blocked && 'text-danger']}>
                {seen ? counted(seen) : t('Not seen')}
              </p>
            </li>
          {/each}
        </ol>
        <p class="mt-3 text-muted-foreground">
          {t('“Not blocked” means that the request reached the application. Rakitra WAF cannot see whether the attack worked.')}
        </p>
      </section>

      <Card>
        <h2 class="text-base/6 font-semibold">{t('Report')}</h2>
        <p class="mt-1 text-muted-foreground">
          {t('Explains this incident in plain words, with what to do now. It holds IPs and addresses of pages, so share it only with people who may see them.')}
        </p>
        <div class="mt-3 flex flex-wrap gap-2">
          {#each formats as format (format.id)}
            <a
              href={reportPath(incident.id, format.id)}
              download
              class="inline-flex min-h-10 items-center rounded-control border bg-card px-4 font-semibold hover:bg-background"
            >
              {t('Download {name}', { name: format.name })}
            </a>
          {/each}
        </div>
        <p class="mt-3 text-xs/5 text-muted-foreground">
          {t('Language: {name}.', { name: reportLanguageName })}
          <a href="/settings/language" class="link" onclick={router.follow}>{t('Choose another language')}</a>
        </p>
      </Card>

      <section>
        <h2 class="mb-3 text-section-title font-semibold">{t('Timeline')}</h2>
        {#if steps.length}
          <ol class="divide-y overflow-hidden rounded-card border bg-card" aria-label={t('Timeline')}>
            {#each steps as step (step.event)}
              <li
                class="relative grid items-center gap-x-4 gap-y-1 px-4 py-3 transition-colors hover:bg-background md:grid-cols-[11rem_minmax(0,1fr)_9rem_6.5rem]"
              >
                <time class="text-muted-foreground" datetime={new Date(step.first).toISOString()}>
                  {formatExact(step.first)}
                </time>
                <div class="min-w-0">
                  <button
                    type="button"
                    class="text-left font-semibold after:absolute after:inset-0"
                    onclick={() => (open = step.event)}
                  >
                    {step.title}
                    <span class="sr-only">, {step.event}</span>
                  </button>
                  {#if step.events > 1}
                    <span class="text-muted-foreground">
                      · {n(step.events, '1 time', '{count} times')}{step.pages > 1 ? `, ${n(step.pages, '1 page', '{count} pages')}` : ''}
                    </span>
                  {/if}
                  <p class="truncate text-muted-foreground" title={step.path}>
                    <span class="font-mono text-xs/4 text-foreground">{step.method} {step.path}</span>
                    · {step.app}
                  </p>
                </div>
                <span class="text-muted-foreground">{stageName(step.stage)}</span>
                <span><Badge name={badge(step.action)} /></span>
              </li>
            {/each}
          </ol>
        {/if}
        {#if left_out}
          <p class="mt-3 text-muted-foreground">
            {n(left_out, '1 event is not in this list, because there are too many or it was deleted already.', '{count} events are not in this list, because there are too many or they were deleted already.')}
          </p>
        {/if}
      </section>
    </div>
    {#if refusing}
      <AccessAdd
        kind="ip"
        apps={incident.apps}
        start={{
          app: incident.apps.length === 1 ? incident.apps[0] : '',
          values: [incident.client],
          reason: t('Incident {id}', { id: incident.id }),
        }}
        onclose={() => (refusing = false)}
        ondone={(text) => (done = text)}
      />
    {/if}
  {/snippet}
</Load>
{#if open}
  <EventDetail id={open} onclose={() => (open = '')} />
{/if}

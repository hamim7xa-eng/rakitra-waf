<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W15b -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import AccessAdd from '$lib/components/access-add.svelte';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatExact } from '$lib/format';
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
</script>

<a href="/activity/incidents" class="link mb-3 inline-block" onclick={router.follow}>← All incidents</a>
<Title text="Incident {id}" about="What one visitor did, in the order in which it happened." />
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
            All events
          </Button>
          {#if session.can('access:write')}
            <Button variant="outline" onclick={() => (refusing = true)}>Block this visitor</Button>
          {/if}
        </div>
      </Card>

      <section>
        <h2 class="mb-3 text-section-title font-semibold">How far it went</h2>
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
                {seen ? counted(seen) : 'Not seen'}
              </p>
            </li>
          {/each}
        </ol>
        <p class="mt-3 text-muted-foreground">
          “Not blocked” means that the request reached the application. Rakitra WAF cannot see
          whether the attack worked.
        </p>
      </section>

      <Card>
        <h2 class="text-base/6 font-semibold">Report</h2>
        <p class="mt-1 text-muted-foreground">
          Explains this incident in plain English, with what to do now. It holds IPs and addresses of
          pages, so share it only with people who may see them.
        </p>
        <div class="mt-3 flex flex-wrap gap-2">
          {#each formats as format (format.id)}
            <a
              href={reportPath(incident.id, format.id)}
              download
              class="inline-flex min-h-10 items-center rounded-control border bg-card px-4 font-semibold hover:bg-background"
            >
              Download {format.name}
            </a>
          {/each}
        </div>
      </Card>

      <section>
        <h2 class="mb-3 text-section-title font-semibold">Timeline</h2>
        {#if steps.length}
          <ol class="divide-y overflow-hidden rounded-card border bg-card" aria-label="Timeline">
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
                      · {step.events} times{step.pages > 1 ? `, ${step.pages} pages` : ''}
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
            {left_out}
            {left_out === 1 ? 'event is' : 'events are'} not in this list, because there are too many or
            they were deleted already.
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
          reason: `Incident ${incident.id}`,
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

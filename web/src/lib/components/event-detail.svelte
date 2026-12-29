<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W15 -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Advice from '$lib/components/advice.svelte';
  import AccessAdd from '$lib/components/access-add.svelte';
  import CopyButton from '$lib/components/copy-button.svelte';
  import Evidence from '$lib/components/evidence.svelte';
  import ExceptionAdd from '$lib/components/exception-add.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { settingOf } from '$lib/events';
  import { incidentPath } from '$lib/incidents';
  import { formatAway, formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { countryName, eventsPath } from '$lib/statistics';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = {
    id: string;
    titles?: RuleTitles;
    onclose: () => void;
    onchange?: () => void;
    /** Shows everything from an IP, when the list is behind this. */
    onclient?: (ip: string) => void;
  };
  let { id, titles = new RuleTitles(), onclose, onchange, onclient }: Props = $props();
  // svelte-ignore state_referenced_locally
  const params = { path: { id } };
  const detail = new Resource(() => ask(api.GET('/api/v1/events/{id}', { params })));
  const heading = $derived(
    detail.data?.event.rules.length
      ? titles.all(detail.data.event.rules.map((hit) => hit.rule))
      : t('Request'),
  );

  let allowing = $state(false);
  let days = $state('30');
  let attackButton = $state<HTMLElement>();
  let refusing = $state<'ip' | 'country'>();
  let error = $state('');
  let done = $state('');
  let busy = $state(false);

  async function judge(verdict: 'attack' | 'mistake') {
    busy = true;
    error = done = '';
    try {
      await ask(api.POST('/api/v1/events/{id}/judge', { params, body: { verdict } }));
      done =
        verdict === 'attack'
          ? t('Marked as an attack. Similar requests are no longer listed as possible mistakes.')
          : t('Added to the possible mistakes, so that someone can decide later.');
      onchange?.();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  /** Opens what the Advisor suggests. Nothing changes until someone decides there. */
  function follow(step: string, setting?: { path: string }) {
    if (step === 'let_through') {
      days = '7';
      allowing = true;
    } else if (step === 'mark_attack') {
      attackButton?.querySelector('button')?.focus();
      attackButton?.scrollIntoView({ block: 'center' });
    } else if (step === 'block_ip') refusing = 'ip';
    else if (step === 'open_setting' && setting) router.go(setting.path);
  }

  function showClient(ip: string) {
    if (onclient) onclient(ip);
    else router.go(eventsPath({ client: ip, hours: 720 }));
  }
</script>

<Dialog title={heading} {onclose} drawer>
  <Load resource={detail}>
    {#snippet children({ event, reasons, request })}
      {const setting = $derived(event.rules
        .map((hit) => settingOf(hit.rule, event.app))
        .find((found) => found))}
      <div class="space-y-6">
        <div class="space-y-3">
          <p class="flex flex-wrap items-center gap-x-3 gap-y-1">
            <Badge name={badge(event.action)} />
            <span title={formatExact(event.time)}>{formatAway(event.time)}</span>
            <span class="text-muted-foreground">{formatExact(event.time)}</span>
          </p>
          <p>
            {#if event.action === 'blocked'}
              {t('This request was stopped and never reached {app}.', { app: event.app })}
              {event.status
                ? t('The visitor got a block page (HTTP {status}).', { status: event.status })
                : t('The visitor got a block page.')}
            {:else}
              {t('This request got through to {app}. It matched a rule, but that rule or application only records, or the score was too low.', { app: event.app })}
            {/if}
          </p>
          <div class="flex flex-wrap items-center gap-3 rounded-card border bg-background px-4 py-2">
            <p class="min-w-0 flex-1">
              <span class="text-muted-foreground">{t('Block ID')}</span>
              <span class="font-mono font-semibold">{event.id}</span>
            </p>
            <CopyButton text={event.id} label={t('Copy')} />
          </div>
          {#if event.incident && !router.path.endsWith(event.incident)}
            <p>
              <a href={incidentPath(event.incident)} class="link" onclick={router.follow}>
                {t('See what else this visitor did')}
              </a>
            </p>
          {/if}
        </div>
        {#if event.error}<Notice kind="warning">{t('Inspection failed: {error}', { error: said(event.error) })}</Notice>{/if}

        {#if reasons.length}
          <section>
            <h3 class="mb-3 text-base/6 font-semibold">
              {event.action === 'blocked' ? t('Why it was blocked') : t('Why it was flagged')}
            </h3>
            <ul class="space-y-4">
              {#each reasons as reason, index (index)}
                <li class="space-y-2">
                  <p>{said(reason.text)}</p>
                  {#if !settingOf(reason.rule, event.app)}<Evidence {reason} />{/if}
                  <p class="text-xs/4 text-muted-foreground">
                    {t('Rule {name}', { name: titles.named(reason.rule, reason.name) })}
                    <span class="font-mono">({reason.rule})</span>
                  </p>
                </li>
              {/each}
            </ul>
            {#if event.score}
              <p class="mt-3 text-muted-foreground">
                {t('Score {score}. {app} blocks from {threshold}.', { score: event.score, app: event.app, threshold: event.threshold })}
              </p>
            {/if}
          </section>
        {/if}

        {#if event.rules.length > 0}
          <section class="rounded-card border border-brand/40 bg-brand/5 p-4">
            <h3 class="font-semibold">
              {setting ? t('Was this right?') : t('Was this a real visitor?')}
            </h3>
            {#if done}
              <p class="mt-2" role="status">
                <span class="text-success" aria-hidden="true">✓</span>
                {done}
              </p>
            {:else if setting}
              <p class="mt-1 text-muted-foreground">
                {t('This comes from your settings and not from what was sent, so change it there.')}
              </p>
              <Button variant="outline" class="mt-3" onclick={() => router.go(setting.path)}>
                {setting.text}
              </Button>
            {:else}
              <p class="mt-1 text-muted-foreground">
                {t('If so, let this value through. If not, there is nothing you need to do.')}
              </p>
              <div class="mt-3 flex flex-wrap gap-2">
                <Button
                  disabled={busy || !session.can('exceptions:write')}
                  onclick={() => {
                    days = '30';
                    allowing = true;
                  }}>{t('Yes, let it through')}</Button
                >
                <span class="contents" bind:this={attackButton}>
                  <Button
                    variant="outline"
                    disabled={busy || !session.can('events:write')}
                    onclick={() => judge('attack')}>{t('No, an attack')}</Button
                  >
                </span>
                <Button
                  variant="ghost"
                  class="font-normal"
                  disabled={busy || !session.can('events:write')}
                  onclick={() => judge('mistake')}>{t('Not sure, decide later')}</Button
                >
              </div>
              {#if !session.can('events:write')}
                <p class="mt-2 text-muted-foreground">{t('Only an Operator or Admin can answer.')}</p>
              {/if}
            {/if}
            <div class="mt-4 empty:hidden">
              <Advice event={event.id} eager onstep={(step) => follow(step, setting)} />
            </div>
          </section>
        {:else if done}<Notice kind="success">{done}</Notice>
        {/if}
        {#if error}<Notice kind="danger">{error}</Notice>{/if}

        <section>
          <h3 class="mb-2 text-base/6 font-semibold">{t('Who sent it')}</h3>
          <p>
            <span class="font-mono">{event.client ?? t('Unknown IP')}</span>
            <span class="text-muted-foreground">
              {[event.country && countryName(event.country), event.asn && `AS${event.asn}`]
                .filter(Boolean)
                .map((part) => `· ${part}`)
                .join(' ')}
            </span>
          </p>
          {#if event.client}
            {const ip = $derived(event.client)}
            <div class="mt-3 flex flex-wrap gap-2">
              <Button variant="outline" onclick={() => showClient(ip)}>{t('Everything from this IP')}</Button>
              {#if session.can('access:write')}
                <Button variant="outline" onclick={() => (refusing = 'ip')}>{t('Block IP')}</Button>
                {#if event.country}
                  <Button variant="outline" onclick={() => (refusing = 'country')}>
                    {t('Block country')}
                  </Button>
                {/if}
              {/if}
            </div>
          {/if}
        </section>

        <section>
          <h3 class="text-base/6 font-semibold">{t('What was sent')}</h3>
          {#if request}
            <p class="text-muted-foreground">{t('Passwords, tokens, and cookies are hidden.')}</p>
            <pre
              class="mt-2 rounded-control border bg-background p-3 font-mono text-xs/5 break-all whitespace-pre-wrap">{request.method} {request.target}
{request.headers.map(([name, value]) => `${name}: ${value}`).join('\n')}{request.body ? `\n\n${request.body}` : ''}</pre>
          {:else}
            <p class="text-muted-foreground">{t('It was not recorded, or was deleted already.')}</p>
          {/if}
        </section>
      </div>
      {#if refusing && event.client}
        <AccessAdd
          kind={refusing}
          apps={[event.app]}
          start={{
            app: event.app,
            values: [(refusing === 'ip' ? event.client : event.country) ?? ''],
            reason: t('Event {id}', { id: event.id }),
          }}
          onclose={() => (refusing = undefined)}
          ondone={(text) => (done = text)}
        />
      {/if}
      {#if allowing}
        <ExceptionAdd
          {event}
          {titles}
          start={days}
          onclose={() => (allowing = false)}
          ondone={(text) => {
            done = text;
            onchange?.();
          }}
        />
      {/if}
    {/snippet}
  </Load>
</Dialog>

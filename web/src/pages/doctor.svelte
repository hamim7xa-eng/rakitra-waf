<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W30 -->
<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { api, ask } from '$lib/api/client';
  import Advice from '$lib/components/advice.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { group, urgency, type Problem, type Urgency } from '$lib/doctor';
  import { formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';

  const findings = new Resource(() => ask(api.GET('/api/v1/doctor')));
  let busy = $state(false);

  async function again() {
    busy = true;
    await findings.refresh();
    busy = false;
  }

  const sorted = (all: Problem[]) => ({
    open: (Object.keys(urgency) as Urgency[])
      .map((level) => ({ level, list: all.filter((item) => item.level === level) }))
      .filter(({ list }) => list.length),
    passed: all.filter((item) => !(item.level in urgency)),
  });

  function verdict(all: Problem[]) {
    const count = (level: string) => all.filter((item) => item.level === level).length;
    const [bad, medium] = [count('critical'), count('medium')];

    if (bad) {
      return {
        look: 'danger' as const,
        title: n(bad, '1 thing to fix now', '{count} things to fix now'),
        text: t('Attackers may get around the protection.'),
      };
    }
    if (medium) {
      return {
        look: 'warning' as const,
        title: n(medium, '1 thing to improve', '{count} things to improve'),
        text: t('Nothing is wide open, but the protection can be better.'),
      };
    }
    return {
      look: 'good' as const,
      title: t('Everything looks good'),
      text: t('No way around the protection was found.'),
    };
  }
</script>

<Title
  text={t('Security check')}
  about={t('Is there a way around the protection? This check looks at your settings and tries a few connections. It changes nothing.')}
/>
<Load resource={findings}>
  {#snippet children(list)}
    {const all = $derived(group(list))}
    {const { open, passed } = $derived(sorted(all))}
    {const { look, title, text } = $derived(verdict(all))}
    <div class="space-y-8">
      <Verdict {look} {title} {text}>
        {#snippet action()}
          <Button onclick={again} disabled={busy}>{busy ? t('Checking…') : t('Check again')}</Button>
        {/snippet}
        <p class="text-muted-foreground">
          {#if findings.updated}{t('Last checked at {time}.', { time: formatExact(findings.updated.getTime()) })}{/if}
          {t('It only sees what this server can see, so it cannot prove that there is no other way.')}
        </p>
      </Verdict>
      <Advice eager />
      {#each open as { level, list } (level)}
        {const { title, symbol, color } = $derived(urgency[level])}
        <div>
          <h2 class="mb-3 flex items-center gap-2 text-section-title font-semibold">
            <span class={color} aria-hidden="true">{symbol}</span>{title}
            <span class="text-base font-normal text-muted-foreground">{list.length}</span>
          </h2>
          <ul class="space-y-3">
            {#each list as problem (problem.title + problem.impact + problem.fix)}
              <li>{@render card(problem)}</li>
            {/each}
          </ul>
        </div>
      {/each}
      {#if passed.length}
        <details class="group rounded-card border bg-card">
          <summary class="flex cursor-pointer list-none items-center gap-3 p-5 font-semibold">
            <span class="text-success" aria-hidden="true">✓</span>
            <span class="flex-1">{t('Already fine ({count})', { count: passed.length })}</span>
            <ChevronDown
              class="size-5 text-muted-foreground transition-transform group-open:rotate-180"
              aria-hidden="true"
            />
          </summary>
          <ul class="border-t">
            {#each passed as item (item.title)}
              <li class="border-t px-5 py-3 first:border-t-0">
                <p class="font-semibold">{item.title}</p>
                {#each item.places as { app, evidence }, index (index)}
                  {#if app || evidence !== item.title}
                    <p class="wrap-anywhere text-muted-foreground">
                      {app ?? ''}{app && evidence !== item.title ? ': ' : ''}{evidence === item.title
                        ? ''
                        : evidence}
                    </p>
                  {/if}
                {/each}
              </li>
            {/each}
          </ul>
        </details>
      {/if}
    </div>
  {/snippet}
</Load>

{#snippet card(problem: Problem)}
  {const { title, impact, fix, tab, places } = $derived(problem)}
  <Card class="space-y-4">
    <div>
      <h3 class="text-base/6 font-semibold">{title}</h3>
      <p class="text-muted-foreground">{impact}</p>
    </div>
    {#if fix}
      <div class="rounded-control border-l-4 border-l-brand bg-background px-4 py-3">
        <p class="font-semibold">{t('What to do')}</p>
        <p class="max-w-prose wrap-anywhere">{fix}</p>
      </div>
    {/if}
    <ul class="divide-y">
      {#each places as { app, evidence }, index (index)}
        <li class="flex flex-wrap items-center gap-x-4 gap-y-2 py-2.5 first:pt-0 last:pb-0">
          <div class="min-w-0 flex-1 basis-56">
            <p class="font-semibold">{app ?? t('This server')}</p>
            {#if evidence}<p class="wrap-anywhere text-muted-foreground">{evidence}</p>{/if}
          </div>
          {#if app && tab && session.can('config:read')}
            <a
              href="/apps/{encodeURIComponent(app)}{tab[0] && `/${tab[0]}`}"
              onclick={router.follow}
              aria-label={t('Open {value} of {app}', { value: tab[1], app })}
              class="inline-flex min-h-10 items-center rounded-control border px-4 font-semibold hover:bg-background"
              >{t('Open {value}', { value: tab[1] })}</a
            >
          {/if}
        </li>
      {/each}
    </ul>
  </Card>
{/snippet}

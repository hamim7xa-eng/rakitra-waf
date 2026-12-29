<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- EZ-09. It only advises. -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import ReadyCard from '$lib/components/ready-card.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Steps from '$lib/components/steps.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { modeChange } from '$lib/rules';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';

  type Item = Schemas['Readiness'];
  const steps: [string, string][] = [
    [t('Record first'), t('The rule writes down what it finds. Nobody is blocked yet.')],
    [t('Check for mistakes'), t('Did it find real visitors? Let those through first.')],
    [t('Start to block'), t('When a week passed without mistakes. You decide.')],
  ];
  /** Every card looks for its own earlier answer, so with more cards they wait for the button. */
  const FEW = 10;
  const order = ['ready', 'review', 'waiting'];

  /** The applications tell whether a rule records because of itself, or of its application. */
  const page = new Resource(async () => {
    const [list, apps] = await Promise.all([
      ask(api.GET('/api/v1/readiness')),
      ask(api.GET('/api/v1/apps')),
    ]);
    const quiet = new Set(apps.filter((app) => app.mode !== 'block').map((app) => app.name));
    const group = (items: Item[], key: (item: Item) => string) => {
      return [...new Set(items.map(key))]
        .map((name) => ({ name, items: items.filter((item) => key(item) === name) }))
        .map(({ name, items }) => {
          const worst = Math.max(...items.map(({ state }) => order.indexOf(state)));
          return { name, items, state: order[worst] ?? 'waiting' };
        })
        .sort((a, b) => order.indexOf(a.state) - order.indexOf(b.state));
    };
    return {
      apps: group(list.filter((item) => quiet.has(item.app)), (item) => item.app),
      rules: group(list.filter((item) => !quiet.has(item.app)), (item) => item.rule),
    };
  });

  let change = $state.raw<{ title: string; send: Send; plan: Schemas['Plan'] }>();
  let error = $state('');
  let done = $state('');

  async function start(id: string, name: string) {
    error = done = '';
    try {
      change = { title: t('{name}: start to block', { name }), ...(await modeChange(id, 'block')) };
    } catch (problem) {
      error = message(problem);
    }
  }
</script>

<Title
  text={t('Ready to block?')}
  about={t('Some rules only record. This page tells when it is safe to let them block, so that no real visitor is turned away by mistake.')}
/>
<Steps {steps} />
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={page}>
  {#snippet children({ apps, rules })}
    {const eager = $derived(apps.length + rules.length <= FEW)}
    {#if apps.length + rules.length === 0}
      <Card class="flex flex-col items-center gap-2 py-12 text-center">
        <CircleCheck class="size-10 text-success" />
        <h2 class="text-section-title font-semibold">{t('Nothing is waiting')}</h2>
        <p class="max-w-md text-muted-foreground">
          {t('Every rule that is on already blocks. A new rule starts by only recording, and then appears here.')}
        </p>
      </Card>
    {/if}
    {#if apps.length}
      <section class="mb-6">
        <h2 class="text-section-title font-semibold">{t('Applications that only record')}</h2>
        <p class="mb-3 text-muted-foreground">
          {t('No rule blocks here, whatever the rule itself is set to.')}
        </p>
        <ul class="space-y-4">
          {#each apps as { name, items, state: ready } (name)}
            <li>
              <ReadyCard
                title={name}
                about={n(items.length, '1 rule records for this application', '{count} rules record for this application')}
                state={ready}
                rows={items.map((item) => ({ label: item.name, item }))}
                subject={{ app: name }}
                {eager}
                action={t('Open its protection mode')}
                onstart={() => router.go(`/apps/${name}`)}
              />
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if rules.length}
      <section>
        <h2 class="text-section-title font-semibold">{t('Rules that only record')}</h2>
        <p class="mb-3 text-muted-foreground">
          {t('What they find still reaches your applications.')}
        </p>
        <ul class="space-y-4">
          {#each rules as { name, items, state: ready } (name)}
            {const title = $derived(items[0]?.name ?? name)}
            <li>
              <ReadyCard
                {title}
                about={name}
                state={ready}
                rows={items.map((item) => ({ label: item.app, item }))}
                test={session.can('replay') ? `/protection/replay#rule=${encodeURIComponent(name)}` : undefined}
                subject={{ rule: name }}
                {eager}
                action={t('Start to block')}
                onstart={session.can('config:write') ? () => start(name, title) : undefined}
              />
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/snippet}
</Load>
{#if change}
  <Review
    title={change.title}
    plan={change.plan}
    send={change.send}
    onclose={() => (change = undefined)}
    ondone={async (text) => {
      done = text;
      await page.refresh();
    }}
  />
{/if}

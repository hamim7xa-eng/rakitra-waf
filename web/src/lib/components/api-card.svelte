<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- One application on the page about APIs: which step it is at, and what to do next. -->
<script lang="ts">
  import { api, ask, message, Refused, type Schemas } from '$lib/api/client';
  import { noExtras, type Settings } from '$lib/apps';
  import ApiList from '$lib/components/api-list.svelte';
  import { endpoints } from '$lib/api-list';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { lower } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { eventsPath } from '$lib/statistics';
  import { n, t } from '$lib/i18n';

  type Schema = NonNullable<NonNullable<Settings['api']>['schema']>;
  let { app }: { app: Schemas['App'] } = $props();
  // Another application gets a card of its own.
  // svelte-ignore state_referenced_locally
  const params = { path: { name: app.name } };
  const id = $props.id();
  const MANY = 100;
  const mayWrite = $derived(session.can('config:write'));

  const detail = new Resource(() => ask(api.GET('/api/v1/apps/{name}', { params })));
  const parts = $derived(detail.data?.settings.api);
  const schema = $derived(parts?.schema);
  const step = $derived(!schema ? 0 : !schema.file ? (schema.learn ? 1 : 0) : 2);
  const blocks = $derived(step === 2 && schema?.mode === 'block');

  /** Nothing was learned yet is an answer, not a problem. */
  const learned = new Resource<unknown>(async () => {
    if (step !== 1) return null;
    try {
      return await ask(api.GET('/api/v1/apps/{name}/schema', { params }));
    } catch (problem) {
      if (problem instanceof Refused && problem.status === 404) return null;
      throw problem;
    }
  });
  const known = $derived(endpoints(learned.data));
  const seen = $derived(known.reduce((sum, { requests }) => sum + (requests ?? 0), 0));
  let strange = $state<number>();

  async function count() {
    const any = { category: null, client: null, incident: null, country: null, action: null, after: null };
    const body = { ...any, app: app.name, rule: 'openapi', since_hours: 24, limit: MANY };
    strange = (await ask(api.POST('/api/v1/events/search', { body }))).length;
  }
  $effect(() => {
    if (step === 2 && session.can('events:read')) void count().catch(() => {});
  });
  $effect(() => {
    if (step !== 1) return;
    void learned.refresh();
    const timer = setInterval(learned.refresh, 10_000);
    return () => clearInterval(timer);
  });

  let shown = $state.raw<{ document: unknown; approved: boolean }>();
  let change = $state.raw<{ title: string; plan: Schemas['Plan']; send: Send }>();
  let error = $state('');
  let done = $state('');
  let busy = $state(false);

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = done = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  /** Shows what changes first. Only this part of the settings is different. */
  async function propose(title: string, next: Schema | null) {
    const { settings, revision } = await ask(api.GET('/api/v1/apps/{name}', { params }));
    const none = { graphql: null, grpc: null, websocket: null };
    const body = {
      settings: { ...settings, api: { ...none, ...settings.api, schema: next } } as Settings,
      profile: null,
      ...noExtras(),
      revision,
      note: `${app.name}: ${lower(title)}`,
    };
    const send: Send = (step) =>
      ask(api.POST('/api/v1/apps/{name}', { params, body: { ...body, ...step } }));
    change = { title, send, plan: await send({ dry_run: true, accept_loosening: false }) };
  }
  const set = (title: string, next: Schema | null) => attempt(() => propose(title, next));
  const guard = (title: string, mode: Schema['mode']) =>
    set(title, { learn: schema?.learn ?? false, file: schema?.file ?? null, mode });
  const learn = () => set(t('Learn the API'), { learn: true, file: null, mode: 'detect' });

  const look = () =>
    attempt(async () => {
      const document = await ask(api.GET('/api/v1/apps/{name}/schema/approved', { params }));
      shown = { document, approved: true };
    });

  const approve = async (file: string) => {
    await propose(t('Use the approved addresses'), { learn: false, file, mode: schema?.mode ?? 'detect' });
    shown = undefined;
  };

  function upload(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    return attempt(async () => {
      let document: unknown;
      try {
        document = JSON.parse(await file.text());
      } catch {
        throw new Refused(t('This is not a JSON file. Export your OpenAPI description as JSON.'), 0);
      }
      if (!endpoints(document).length) throw new Refused(t('No addresses were found in this file.'), 0);
      shown = { document, approved: false };
    });
  }

  const steps = [t('Learn'), t('Check the list'), t('Guard')];
  /** Which of the steps someone is at. */
  const at = $derived(step === 2 ? 2 : step === 1 && known.length ? 1 : step === 1 ? 0 : -1);
  const others = $derived(
    [parts?.graphql && 'GraphQL', parts?.grpc && 'gRPC', parts?.websocket && 'WebSocket'].filter(Boolean),
  );
</script>

<Card class="p-0">
  <article aria-labelledby={id}>
    <div class="flex flex-wrap items-center gap-x-6 gap-y-3 p-5">
      <div class="min-w-0 flex-1 basis-56">
        <h3 {id} class="text-base/6 font-semibold wrap-anywhere">{app.name}</h3>
        <p class="wrap-anywhere text-muted-foreground">{app.domains.join(', ')}</p>
      </div>
      {#if at >= 0}
        <ol class="flex flex-wrap items-center gap-x-4 gap-y-1" aria-label={t('Steps')}>
          {#each steps as text, index (text)}
            <li
              class={['flex items-center gap-1.5', index === at ? 'font-semibold' : 'text-muted-foreground']}
              aria-current={index === at ? 'step' : undefined}
            >
              <span
                aria-hidden="true"
                class={[
                  'grid size-5 place-items-center rounded-full text-xs/5',
                  index === at
                    ? 'bg-brand text-card'
                    : index < at
                      ? 'bg-success/10 text-success'
                      : 'bg-border',
                ]}>{index < at ? '✓' : index + 1}</span
              >{text}
            </li>
          {/each}
        </ol>
      {/if}
    </div>
    <div class="flex flex-wrap items-center gap-x-6 gap-y-4 border-t p-5">
      <div class="min-w-0 flex-1 basis-72">
        {#if !detail.data}
          <p class="text-muted-foreground">{detail.error || t('Loading…')}</p>
        {:else if step === 0}
          <p class="font-semibold">{t('Not used')}</p>
          <p class="text-muted-foreground">
            {t('Fine for a normal website. The other rules protect it.')}
          </p>
        {:else if step === 1 && !known.length}
          <p class="font-semibold">{t('Waiting for the first request')}</p>
          <p class="text-muted-foreground">
            {t('Use your app as you normally do. What it asks for appears here.')}
          </p>
        {:else if step === 1}
          <p class="font-semibold">
            {t('Found {addresses} in {requests}', {
              addresses: n(known.length, '1 address', '{count} addresses'),
              requests: n(seen, '1 request', '{count} requests'),
            })}
          </p>
          <p class="text-muted-foreground">
            {t('Wait until every part of your app was used, usually a few days. Then check the list. It starts again when the service restarts.')}
          </p>
        {:else}
          <p class={['font-semibold', blocks ? 'text-success' : 'text-warning']}>
            {#if blocks}
              {t('● Blocks what is not on the list')}
            {:else if schema?.mode === 'off'}
              {t('○ Paused. The list is kept, but not used')}
            {:else}
              {t('◐ Only records what is not on the list')}
            {/if}
          </p>
          <p class="text-muted-foreground">
            {#if strange === undefined}
              {t('Requests are compared with the list you approved.')}
            {:else if strange === 0}
              {t('No request outside the list was recorded in the last 24 hours.')}
            {:else}
              {strange === MANY
                ? t('{count} or more requests did not fit in the last 24 hours.', { count: MANY })
                : n(strange, '1 request did not fit in the last 24 hours.', '{count} requests did not fit in the last 24 hours.')}
              <a href={eventsPath({ app: app.name, rule: 'openapi', hours: 24 })} class="link" onclick={router.follow}>{t('Look at them')}</a>
            {/if}
          </p>
          {#if blocks && app.mode !== 'block'}
            <p class="mt-1 text-warning">
              {t('⚠ Nothing is blocked yet, because the application itself is not in Protect mode.')}
            </p>
          {/if}
        {/if}
      </div>
      {#if detail.data}
        <div class="flex flex-wrap gap-2">
          {#if step === 2}
            <Button variant="outline" disabled={busy} onclick={look}>{t('See the list')}</Button>
          {/if}
          {#if step === 1 && known.length}
            <Button
              disabled={busy}
              onclick={() => (shown = { document: learned.data, approved: false })}>{t('Check the list')}</Button
            >
          {/if}
          {#if mayWrite}
            {#if step === 0}
              <Button variant="outline" disabled={busy} onclick={learn}>{t('Start learning')}</Button>
            {:else if step === 2}
              {#if blocks}
                <Button
                  variant="outline"
                  disabled={busy}
                  onclick={() => guard(t('Only record'), 'detect')}>{t('Only record')}</Button
                >
              {:else}
                <Button
                  disabled={busy}
                  onclick={() => guard(t('Start to block'), 'block')}>{t('Start to block')}</Button
                >
              {/if}
            {/if}
          {/if}
        </div>
      {/if}
    </div>
    {#if error || done}
      <div class="px-5 pb-5">
        {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
        {#if done}<Notice kind="success">{done}</Notice>{/if}
      </div>
    {/if}
    {#if detail.data}
      <div class="flex flex-wrap items-center gap-x-5 gap-y-2 border-t bg-background/60 px-5 py-3">
        <p class="min-w-0 flex-1 basis-56 text-muted-foreground">
          {others.length ? t('Also checked: {value}', { value: others.join(', ') }) : t('GraphQL, gRPC, and WebSocket: not used')}
        </p>
        {#if mayWrite}
          <label
            class="link cursor-pointer has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
          >
            {t('Upload an OpenAPI file')}
            <input
              type="file"
              accept=".json,application/json"
              class="sr-only"
              aria-label={t('Upload an OpenAPI file for {name}', { name: app.name })}
              onchange={(event) => upload(event.currentTarget)}
            />
          </label>
          {#if step === 2}
            <button type="button" class="link cursor-pointer" disabled={busy} onclick={learn}>{t('Learn again')}</button>
          {/if}
          {#if schema}
            <button
              type="button"
              class="link cursor-pointer"
              disabled={busy}
              onclick={() => set(t('Stop using the address list'), null)}>{t('Turn off')}</button
            >
          {/if}
        {/if}
        <a href="/apps/{encodeURIComponent(app.name)}/api" class="link" onclick={router.follow}>{t('All settings')}</a>
      </div>
    {/if}
  </article>
</Card>

{#if shown}
  <ApiList
    name={app.name}
    document={shown.document}
    approved={shown.approved}
    onclose={() => (shown = undefined)}
    onapprove={mayWrite ? approve : undefined}
  />
{/if}
{#if change}
  <Review
    title="{change.title}: {app.name}"
    plan={change.plan}
    send={change.send}
    onclose={() => (change = undefined)}
    ondone={async (text) => {
      done = text;
      await Promise.all([detail.refresh(), learned.refresh()]);
    }}
  />
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W36 -->
<script lang="ts">
  import FileText from '@lucide/svelte/icons/file-text';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Diff from '$lib/components/diff.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { lineDiff } from '$lib/diff';
  import { download, formatAway, formatExact, formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Change = { title: string; send: Send };

  const versions = new Resource(() => ask(api.GET('/api/v1/config/versions')));
  const mayWrite = $derived(session.can('config:write'));
  const STEP = 20;
  let limit = $state(STEP);
  let shown = $state.raw<{ now: Schemas['VersionDetail']; before?: string }>();
  let view = $state('changes');
  let writing = $state(false);
  let loading = $state(false);
  let yaml = $state('');
  let note = $state('');
  let change = $state.raw<Change>();
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');
  let done = $state('');

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const read = (id: number) =>
    ask(api.GET('/api/v1/config/versions/{id}', { params: { path: { id } } }));

  /** With the version before it, to show what changed. */
  const show = (index: number) =>
    attempt(async () => {
      done = '';
      const [now, before] = await Promise.all(
        (versions.data ?? []).slice(index, index + 2).map(({ id }) => read(id)),
      );
      view = before ? 'changes' : 'file';
      if (now) shown = { now, before: before?.yaml };
    });

  const save = () =>
    attempt(async () => {
      const id = versions.data?.[0]?.id;
      if (id !== undefined) keep(await read(id));
    });
  const keep = ({ version, yaml }: Schemas['VersionDetail']) =>
    download(`rakitra-waf-${version.id}.yaml`, yaml, 'text/yaml');

  async function reload() {
    done = error = '';
    const { apps, warnings } = await ask(api.POST('/api/v1/config/reload'));
    done = [t('The file was loaded. Applications: {apps}.', { apps }), ...warnings.map(said)].join(' ');
    await versions.refresh();
  }

  const edit = () =>
    attempt(async () => {
      done = note = '';
      const id = versions.data?.[0]?.id;
      if (id !== undefined) {
        yaml = (await read(id)).yaml;
      }
      writing = true;
    });

  /** Nothing changes before the plan is shown and confirmed. */
  const preview = (next: Change) =>
    attempt(async () => {
      done = '';
      plan = await next.send({ dry_run: true, accept_loosening: false });
      change = next;
      writing = false;
    });

  const rollback = (version: number) =>
    preview({
      title: t('Go back to version {version}', { version }),
      send: (step) => ask(api.POST('/api/v1/config/rollback', { body: { version, ...step } })),
    });

  function apply(event: SubmitEvent) {
    event.preventDefault();
    const body = { yaml, note };
    void preview({
      title: t('Change the configuration'),
      send: (step) => ask(api.POST('/api/v1/config/apply', { body: { ...body, ...step } })),
    });
  }
</script>

<Title
  text={t('Configuration')}
  about={t('All settings of this server are in one file. Every change, also one made elsewhere in this panel, becomes a new version. You can always go back.')}
>
  <Button variant="outline" onclick={save} disabled={busy || !versions.data?.length}>{t('Download')}</Button>
  {#if mayWrite}<Button variant="outline" onclick={() => (loading = true)}>{t('Load the file again')}</Button>{/if}
  {#if mayWrite}<Button onclick={edit} disabled={busy || !versions.data}>{t('Edit as text')}</Button>{/if}
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error && !change && !writing}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={versions} empty={t('No versions are stored yet.')}>
  {#snippet children(list)}
    <h2 class="mb-3 text-section-title font-semibold">{t('History')}</h2>
    <ol class="rounded-card border bg-card" aria-label={t('Versions, the newest first')}>
      {#each list.slice(0, limit) as version, index (version.id)}
        <li
          class={[
            'flex flex-wrap items-center gap-x-6 gap-y-3 border-t border-l-4 px-5 py-4 first:rounded-t-card first:border-t-0 last:rounded-b-card',
            index === 0 ? 'border-l-brand' : 'border-l-transparent',
          ]}
        >
          <div class="min-w-0 flex-1 basis-72">
            <p class="flex flex-wrap items-center gap-x-2 gap-y-1">
              <strong class="inline-block wrap-anywhere first-letter:uppercase">{said(version.note ?? '') || t('Changed without a note')}</strong>
              {#if index === 0}
                <span class="rounded-full bg-brand/10 px-2 text-xs/5 font-semibold text-brand">{t('In use')}</span>
              {/if}
            </p>
            <p class="wrap-anywhere text-muted-foreground" title={formatExact(version.time)}>
              {t('Version {id}', { id: version.id })} · {version.actor === 'system' ? t('the server itself') : version.actor},
              {formatAway(version.time)}
            </p>
          </div>
          <div class="flex flex-wrap gap-2">
            {#if mayWrite && index > 0}
              <Button
                variant="ghost"
                disabled={busy}
                aria-label={t('Go back to version {id}', { id: version.id })}
                onclick={() => rollback(version.id)}>{t('Go back to this')}</Button
              >
            {/if}
            <Button
              variant="outline"
              disabled={busy}
              aria-label={t('What changed in version {id}', { id: version.id })}
              onclick={() => show(index)}>{t('What changed?')}</Button
            >
          </div>
        </li>
      {/each}
    </ol>
    {#if list.length > limit}
      <Button variant="outline" class="mt-4" onclick={() => (limit += STEP)}>
        {t('Show more ({value} left)', { value: formatNumber(list.length - limit) })}
      </Button>
    {/if}
  {/snippet}
</Load>

{#if shown}
  {const { now, before } = $derived(shown)}
  <Dialog title={t('Version {id}', { id: now.version.id })} onclose={() => (shown = undefined)} drawer>
    <div class="space-y-4">
      <p class="wrap-anywhere text-muted-foreground first-letter:uppercase">
        {said(now.version.note ?? '') || t('Changed without a note')} · {formatExact(now.version.time)}
      </p>
      <div class="flex flex-wrap items-center justify-between gap-3">
        {#if before !== undefined}
          <Choice
            label={t('Show')}
            options={[
              { value: 'changes', label: t('What changed') },
              { value: 'file', label: t('Whole file') },
            ]}
            bind:value={view}
          />
        {/if}
        <Button variant="outline" onclick={() => keep(now)}>{t('Download')}</Button>
      </div>
      {#if view === 'changes' && before !== undefined}
        {const changes = $derived(lineDiff(before, now.yaml))}
        {#if changes}
          <p class="text-muted-foreground">
            {t('Lines with + are new, and lines with - are gone, compared with the version before.')}
          </p>
          <Diff text={changes} />
        {:else}
          <div class="flex items-start gap-3 rounded-card border p-4">
            <FileText class="size-5 shrink-0 text-muted-foreground" aria-hidden="true" />
            <p>
              {t('The file did not change. The server also makes a version when an exception is added or ended. The note above says what happened.')}
            </p>
          </div>
        {/if}
      {:else}
        <pre
          class="rounded-control border bg-background p-3 font-mono text-xs/4 whitespace-pre-wrap wrap-anywhere">{now.yaml}</pre>
      {/if}
      {#if now.exceptions.length}
        <h3 class="font-semibold">{t('Exceptions that were active then')}</h3>
        <ul class="list-disc pl-5">
          {#each now.exceptions as line (line)}<li class="wrap-anywhere">{line}</li>{/each}
        </ul>
      {/if}
    </div>
  </Dialog>
{/if}
{#if loading}
  <Confirm
    title={t('Load the file again')}
    action={t('Load')}
    onclose={() => (loading = false)}
    onconfirm={reload}
  >
    <p>
      {t('Do this after someone changed the file on the server. No connection is dropped. If the file has a mistake, the old settings stay in use.')}
    </p>
  </Confirm>
{/if}
{#if writing}
  <Dialog title={t('Edit as text')} onclose={() => (writing = false)} drawer>
    <form onsubmit={apply} class="space-y-4">
      <p class="text-muted-foreground">
        {t('For settings that have no page in this panel. You first see what changes, and mistakes are refused.')}
      </p>
      <Field label={t('Configuration (YAML)')}>
        {#snippet control(id)}
          <textarea
            {id}
            class="field h-[50dvh] py-2 font-mono text-xs/4"
            spellcheck="false"
            required
            bind:value={yaml}
          ></textarea>
        {/snippet}
      </Field>
      <Field
        label={t('Why do you change it?')}
        hint={t('Shown in the history. It helps to find this version later.')}
        placeholder={t('Add the new shop domain')}
        bind:value={note}
      />
      {#if error}
        <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
      {/if}
      <div class="flex justify-end">
        <Button type="submit" disabled={busy}>{t('Review changes')}</Button>
      </div>
    </form>
  </Dialog>
{/if}
{#if change && plan}
  <Review
    title={change.title}
    {plan}
    send={change.send}
    onclose={() => (change = undefined)}
    ondone={async (text) => {
      done = text;
      await versions.refresh();
    }}
  />
{/if}

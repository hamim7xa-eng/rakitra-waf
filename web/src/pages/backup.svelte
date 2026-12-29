<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W38, backups -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import BackupSettings from '$lib/components/backup-settings.svelte';
  import RestartNote from '$lib/components/restart-note.svelte';
  import Steps from '$lib/components/steps.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  const backups = new Resource(() => ask(api.GET('/api/v1/backups')));
  let asking = $state.raw<{ name: string; action: 'restore' | 'remove' }>();
  let passphrase = $state('');
  let busy = $state(false);
  let done = $state('');
  let error = $state('');

  const size = (bytes: number) =>
    bytes < 1024 * 1024
      ? `${formatNumber(Math.ceil(bytes / 1024))} KB`
      : `${formatNumber(Math.ceil(bytes / 1024 / 1024))} MB`;

  async function attempt(work: () => Promise<string>) {
    busy = true;
    done = error = '';
    try {
      done = await work();
      await backups.refresh();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const create = () =>
    attempt(async () => {
      const file: Schemas['BackupFile'] = await ask(api.POST('/api/v1/backups'));
      return t('Backup made: {name}. Download it, and keep it somewhere else.', { name: file.name });
    });

  const cancel = () =>
    attempt(async () => said((await ask(api.POST('/api/v1/backups/cancel-restore'))).message));

  async function confirm() {
    if (!asking) return;
    const params = { path: { name: asking.name } };
    done = error = '';
    if (asking.action === 'restore') {
      const body = { passphrase };
      await ask(api.POST('/api/v1/backups/{name}/restore', { params, body }));
    } else {
      done = said((await ask(api.POST('/api/v1/backups/{name}/remove', { params }))).message);
    }
    await backups.refresh();
  }

  function open(name: string, action: 'restore' | 'remove') {
    passphrase = '';
    asking = { name, action };
  }

  const WEEK = 7 * 24 * 3600 * 1000;
  function verdict(found: Schemas['Backups']) {
    const newest = found.files[0];
    const plan = {
      daily: t('A new one is made every day.'),
      weekly: t('A new one is made every week.'),
      off: t('Automatic backups are off, so remember to make new ones.'),
    }[found.schedule];
    if (found.error) {
      return { look: 'danger' as const, title: t('The last backup did not work'), text: said(found.error) };
    }
    if (!newest) {
      return { look: 'warning' as const, title: t('There is no backup yet'), text: plan };
    }
    const old = Date.now() - newest.time > WEEK + WEEK / 7;
    return {
      look: old || found.schedule === 'off' ? ('warning' as const) : ('good' as const),
      title: t('The newest backup is from {time}', { time: formatAway(newest.time) }),
      text: plan,
    };
  }
</script>

<Title
  text={t('Backup')}
  about={t('A copy of everything this server needs: settings, accounts, events, and keys. With it you can start again after a mistake or on a new server.')}
/>
<Load resource={backups}>
  {#snippet children(found)}
    <div class="space-y-4">
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if found.pending}
        <Verdict
          look="warning"
          title={t('Restart the service to finish restoring')}
          text={n(found.pending.apps, 'The backup of {time} is ready, with 1 application. Until the restart, nothing changes.', 'The backup of {time} is ready, with {count} applications. Until the restart, nothing changes.', { time: formatTime(found.pending.time) })}
        >
          {#snippet action()}
            <Button variant="outline" disabled={busy} onclick={cancel}>{t('Cancel restore')}</Button>
          {/snippet}
          <div class="space-y-3">
            <RestartNote />
            {#if found.pending.missing.length}
              <div>
                <p>{t('These files are not on this server, and restoring does not bring them back:')}</p>
                <ul class="list-disc pl-5 font-mono text-xs/5">
                  {#each found.pending.missing as path (path)}
                    <li class="wrap-anywhere">{path}</li>
                  {/each}
                </ul>
              </div>
            {/if}
          </div>
        </Verdict>
      {/if}
      {#if found.passphrase_set}
        <Verdict {...verdict(found)}>
          {#snippet action()}
            <Button disabled={busy} onclick={create}>{busy ? t('Working…') : t('Back up now')}</Button>
          {/snippet}
        </Verdict>
        {@render list(found)}
      {:else}
        <Verdict
          look="warning"
          title={t('Backups are not set up yet')}
          text={t('If this server breaks now, everything has to be set up again by hand. This takes a minute.')}
        />
        <div class="px-1 pt-2">
          <Steps
            steps={[
              [t('Choose a passphrase'), t('It locks the backups, so that nobody else can read them.')],
              [t('Choose how often'), t('The server then makes backups by itself.')],
              [t('Keep a copy elsewhere'), t('Download one now and then. A backup on this server is lost with it.')],
            ]}
          />
        </div>
        {#if found.files.length}{@render list(found)}{/if}
      {/if}

      <BackupSettings {found} refresh={backups.refresh} />
    </div>
  {/snippet}
</Load>

{#snippet list(found: Schemas['Backups'])}
  {#if found.files.length}
    <Card class="p-0">
      <div class="border-b px-5 py-4">
        <h2 class="text-base/6 font-semibold">{t('Your backups')}</h2>
        <p class="wrap-anywhere text-muted-foreground">
          {t('They are on this server, in {directory}. Download a copy and keep it somewhere else.', { directory: found.directory })}
        </p>
      </div>
      <ul aria-label={t('Your backups')}>
        {#each found.files as file (file.name)}
          <li class="flex flex-wrap items-center gap-x-6 gap-y-3 border-t px-5 py-4 first:border-t-0">
            <div class="min-w-0 flex-1 basis-64">
              <p class="font-semibold">{formatTime(file.time)}</p>
              <p class="text-muted-foreground">
                {file.automatic ? t('Made automatically') : t('Made by hand')} · {size(file.bytes)}
              </p>
              <p class="font-mono text-xs/5 wrap-anywhere text-muted-foreground">{file.name}</p>
            </div>
            <div class="flex flex-wrap gap-2">
              <Button variant="ghost" onclick={() => open(file.name, 'remove')}>{t('Delete')}</Button>
              <Button variant="outline" onclick={() => open(file.name, 'restore')}>{t('Restore')}</Button>
              <a
                href="/api/v1/backups/{encodeURIComponent(file.name)}/download"
                download
                class="inline-flex min-h-10 items-center rounded-control border bg-card px-4 font-semibold hover:bg-background"
              >
                {t('Download')}
              </a>
            </div>
          </li>
        {/each}
      </ul>
    </Card>
  {/if}
{/snippet}

{#if asking}
  <Confirm
    title={asking.action === 'restore' ? t('Restore this backup?') : t('Delete this backup?')}
    action={asking.action === 'restore' ? t('Prepare restore') : t('Delete')}
    name={asking.action === 'restore' ? 'restore' : undefined}
    onclose={() => (asking = undefined)}
    onconfirm={confirm}
  >
    <p class="font-mono text-xs/4 wrap-anywhere">{asking.name}</p>
    {#if asking.action === 'restore'}
      <p>
        {t('Everything goes back to how it was in this backup: settings, accounts, passwords, and events. This happens when you restart the service, not before. The current files are moved aside, not deleted.')}
      </p>
      <Field label={t('Passphrase of this backup')} type="password" autocomplete="off" required bind:value={passphrase} />
    {:else}
      <p>{t('It cannot be brought back. Copies you downloaded stay.')}</p>
    {/if}
  </Confirm>
{/if}

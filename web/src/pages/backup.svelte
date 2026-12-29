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
      return `Backup made: ${file.name}. Download it, and keep it somewhere else.`;
    });

  const cancel = () =>
    attempt(async () => (await ask(api.POST('/api/v1/backups/cancel-restore'))).message);

  async function confirm() {
    if (!asking) return;
    const params = { path: { name: asking.name } };
    done = error = '';
    if (asking.action === 'restore') {
      const body = { passphrase };
      await ask(api.POST('/api/v1/backups/{name}/restore', { params, body }));
    } else {
      done = (await ask(api.POST('/api/v1/backups/{name}/remove', { params }))).message;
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
      daily: 'A new one is made every day.',
      weekly: 'A new one is made every week.',
      off: 'Automatic backups are off, so remember to make new ones.',
    }[found.schedule];
    if (found.error) {
      return { look: 'danger' as const, title: 'The last backup did not work', text: found.error };
    }
    if (!newest) {
      return { look: 'warning' as const, title: 'There is no backup yet', text: plan };
    }
    const old = Date.now() - newest.time > WEEK + WEEK / 7;
    return {
      look: old || found.schedule === 'off' ? ('warning' as const) : ('good' as const),
      title: `The newest backup is from ${formatAway(newest.time)}`,
      text: plan,
    };
  }
</script>

<Title
  text="Backup"
  about="A copy of everything this server needs: settings, accounts, events, and keys. With it you can start again after a mistake or on a new server."
/>
<Load resource={backups}>
  {#snippet children(found)}
    <div class="space-y-4">
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if found.pending}
        <Verdict
          look="warning"
          title="Restart the service to finish restoring"
          text={`The backup of ${formatTime(found.pending.time)} is ready, with ${found.pending.apps} ${found.pending.apps === 1 ? 'application' : 'applications'}. Until the restart, nothing changes.`}
        >
          {#snippet action()}
            <Button variant="outline" disabled={busy} onclick={cancel}>Cancel restore</Button>
          {/snippet}
          <div class="space-y-3">
            <RestartNote />
            {#if found.pending.missing.length}
              <div>
                <p>These files are not on this server, and restoring does not bring them back:</p>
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
            <Button disabled={busy} onclick={create}>{busy ? 'Working…' : 'Back up now'}</Button>
          {/snippet}
        </Verdict>
        {@render list(found)}
      {:else}
        <Verdict
          look="warning"
          title="Backups are not set up yet"
          text="If this server breaks now, everything has to be set up again by hand. This takes a minute."
        />
        <div class="px-1 pt-2">
          <Steps
            steps={[
              ['Choose a passphrase', 'It locks the backups, so that nobody else can read them.'],
              ['Choose how often', 'The server then makes backups by itself.'],
              ['Keep a copy elsewhere', 'Download one now and then. A backup on this server is lost with it.'],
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
        <h2 class="text-base/6 font-semibold">Your backups</h2>
        <p class="wrap-anywhere text-muted-foreground">
          They are on this server, in {found.directory}. Download a copy and keep it somewhere else.
        </p>
      </div>
      <ul aria-label="Your backups">
        {#each found.files as file (file.name)}
          <li class="flex flex-wrap items-center gap-x-6 gap-y-3 border-t px-5 py-4 first:border-t-0">
            <div class="min-w-0 flex-1 basis-64">
              <p class="font-semibold">{formatTime(file.time)}</p>
              <p class="text-muted-foreground">
                {file.automatic ? 'Made automatically' : 'Made by hand'} · {size(file.bytes)}
              </p>
              <p class="font-mono text-xs/5 wrap-anywhere text-muted-foreground">{file.name}</p>
            </div>
            <div class="flex flex-wrap gap-2">
              <Button variant="ghost" onclick={() => open(file.name, 'remove')}>Delete</Button>
              <Button variant="outline" onclick={() => open(file.name, 'restore')}>Restore</Button>
              <a
                href="/api/v1/backups/{encodeURIComponent(file.name)}/download"
                download
                class="inline-flex min-h-10 items-center rounded-control border bg-card px-4 font-semibold hover:bg-background"
              >
                Download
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
    title={asking.action === 'restore' ? 'Restore this backup?' : 'Delete this backup?'}
    action={asking.action === 'restore' ? 'Prepare restore' : 'Delete'}
    name={asking.action === 'restore' ? 'restore' : undefined}
    onclose={() => (asking = undefined)}
    onconfirm={confirm}
  >
    <p class="font-mono text-xs/4 wrap-anywhere">{asking.name}</p>
    {#if asking.action === 'restore'}
      <p>
        Everything goes back to how it was in this backup: settings, accounts, passwords, and events.
        This happens when you restart the service, not before. The current files are moved aside, not
        deleted.
      </p>
      <Field label="Passphrase of this backup" type="password" autocomplete="off" required bind:value={passphrase} />
    {:else}
      <p>It cannot be brought back. Copies you downloaded stay.</p>
    {/if}
  </Confirm>
{/if}

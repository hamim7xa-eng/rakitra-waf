<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W38, backups -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import BackupSettings from '$lib/components/backup-settings.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber, formatTime } from '$lib/format';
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
      return `${file.name} created.`;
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
</script>

<Title text="Backup" about="Configuration, database, and key files in one encrypted file." />
<Load resource={backups}>
  {#snippet children(found)}
    <div class="space-y-6">
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if found.error}<Notice kind="danger">The last backup failed: {found.error}</Notice>{/if}
      {#if found.pending}
        <Notice kind="warning">
          <p class="font-semibold">
            A restore from {found.pending.name} is waiting for the service to restart.
          </p>
          <p>
            Created {formatTime(found.pending.time)}, version {found.pending.version},
            {found.pending.apps} applications. Run
            <code class="font-mono">sudo systemctl restart rakitra-waf</code> on the server.
          </p>
          {#if found.pending.missing.length}
            <p>Not on this server and not written by the service:</p>
            <ul class="list-disc pl-5">
              {#each found.pending.missing as path (path)}
                <li class="wrap-anywhere">{path}</li>
              {/each}
            </ul>
          {/if}
          <Button variant="outline" class="mt-2" disabled={busy} onclick={cancel}>
            Cancel restore
          </Button>
        </Notice>
      {/if}

      <div class="space-y-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="text-section-title font-semibold">Backups</h2>
          <Button disabled={busy || !found.passphrase_set} onclick={create}>
            {busy ? 'Working…' : 'Back up now'}
          </Button>
        </div>
        {#if !found.passphrase_set}
          <p>Set a passphrase below before creating a backup.</p>
        {/if}
        <p class="wrap-anywhere text-muted-foreground">
          Stored in {found.directory} on this server. Download a copy to another place.
        </p>
        {#if found.files.length === 0}
          <p class="text-muted-foreground">No backups yet.</p>
        {:else}
          <table class="table">
            <thead>
              <tr><th>Created</th><th>Size</th><th>Type</th><th>Manage</th></tr>
            </thead>
            <tbody>
              {#each found.files as file (file.name)}
                <tr>
                  <td>
                    {formatTime(file.time)}<br />
                    <span class="font-mono text-xs/4 wrap-anywhere">{file.name}</span>
                  </td>
                  <td data-label="Size">{size(file.bytes)}</td>
                  <td data-label="Type">{file.automatic ? 'Automatic' : 'Manual'}</td>
                  <td>
                    <div class="flex flex-wrap gap-2">
                      <a
                        href="/api/v1/backups/{encodeURIComponent(file.name)}/download"
                        download
                        class="inline-flex min-h-10 items-center rounded-control border bg-card px-4 font-semibold hover:bg-background"
                      >
                        Download
                      </a>
                      <Button variant="outline" onclick={() => open(file.name, 'restore')}>
                        Restore
                      </Button>
                      <Button variant="outline" onclick={() => open(file.name, 'remove')}>
                        Delete
                      </Button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </div>

      <BackupSettings {found} refresh={backups.refresh} />
    </div>
  {/snippet}
</Load>

{#if asking}
  <Confirm
    title={asking.action === 'restore' ? 'Restore backup' : 'Delete backup'}
    action={asking.action === 'restore' ? 'Prepare restore' : 'Delete'}
    name={asking.action === 'restore' ? 'restore' : undefined}
    onclose={() => (asking = undefined)}
    onconfirm={confirm}
  >
    <p class="font-mono text-xs/4 wrap-anywhere">{asking.name}</p>
    {#if asking.action === 'restore'}
      <p>
        The configuration, database, and key files are replaced with the contents of this backup when
        the service restarts. Accounts and passwords go back to how they were when it was made. The
        current files are moved aside, not deleted.
      </p>
      <Field label="Passphrase" type="password" autocomplete="off" required bind:value={passphrase} />
    {:else}
      <p>This backup file is deleted permanently.</p>
    {/if}
  </Confirm>
{/if}

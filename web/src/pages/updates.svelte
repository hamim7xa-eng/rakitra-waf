<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W38, updates -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatNumber } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';

  const updates = new Resource(() => ask(api.GET('/api/v1/updates')));
  let files = $state<FileList>();
  let busy = $state(false);
  let done = $state('');
  let error = $state('');

  async function attempt(work: () => Promise<string>) {
    busy = true;
    done = error = '';
    try {
      done = await work();
      await updates.refresh();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const prepared = (version: string) =>
    `Version ${version} is ready and its signature is valid. Restart the service to install it.`;

  const check = () =>
    attempt(async () => {
      const found = await ask(api.POST('/api/v1/updates/check'));
      return found.available ? '' : 'There is no newer version.';
    });

  const download = () =>
    attempt(async () => prepared((await ask(api.POST('/api/v1/updates/download'))).version));

  const cancel = () =>
    attempt(async () => (await ask(api.POST('/api/v1/updates/cancel'))).message);

  function upload(event: SubmitEvent) {
    event.preventDefault();
    const file = files?.[0];
    if (!file) return;
    return attempt(async () => {
      const staged = await ask(
        api.POST('/api/v1/updates/upload', {
          // The file as it is, not as JSON.
          body: file as unknown as number[],
          bodySerializer: (body) => body as unknown as Blob,
          headers: { 'Content-Type': 'application/octet-stream' },
        }),
      );
      return prepared(staged.version);
    });
  }
</script>

<Title text="Updates" about="Only packages signed with the release key are installed." />
<Load resource={updates}>
  {#snippet children(found)}
    <div class="space-y-6">
      {#if done}<Notice kind="success">{done}</Notice>{/if}
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if !found.trusted}
        <Notice kind="warning">
          This program was built without a release key, so it does not install updates.
        </Notice>
      {/if}
      {#if found.pending}
        <Notice kind="warning">
          <p class="font-semibold">Version {found.pending.version} is waiting for the service to restart.</p>
          <p>
            Run <code class="font-mono">sudo systemctl restart rakitra-waf</code> on the server.
          </p>
          <Button variant="outline" class="mt-2" disabled={busy} onclick={cancel}>
            Cancel update
          </Button>
        </Notice>
      {/if}

      <Card class="space-y-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <p>Version {found.version} ({found.target})</p>
          <Button disabled={busy || !found.trusted || !found.source} onclick={check}>
            {busy ? 'Working…' : 'Check for updates'}
          </Button>
        </div>
        <p class="wrap-anywhere text-muted-foreground">
          {#if found.source}
            Release source: {found.source}. It is contacted only when you press the button.
          {:else}
            No release source is set (update.url in the configuration file).
          {/if}
        </p>
        {#if found.available}
          <h2 class="text-section-title font-semibold">Version {found.available.version}</h2>
          <p class="whitespace-pre-wrap">{found.available.notes}</p>
          <p class="text-muted-foreground">
            ✓ Signature valid · {formatNumber(Math.ceil(found.available.bytes / 1024 / 1024))} MB
          </p>
          <div class="flex justify-end">
            <Button disabled={busy} onclick={download}>Download and prepare</Button>
          </div>
        {/if}
      </Card>

      <Card>
        <form onsubmit={upload} class="space-y-4">
          <h2 class="text-section-title font-semibold">Offline package</h2>
          <Field label="Package file (.rkpkg)">
            {#snippet control(id)}
              <input {id} type="file" accept=".rkpkg" class="field py-2" bind:files />
            {/snippet}
          </Field>
          <div class="flex justify-end">
            <Button type="submit" disabled={busy || !found.trusted || !files?.length}>
              Upload package
            </Button>
          </div>
        </form>
      </Card>
    </div>
  {/snippet}
</Load>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W36 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { download, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  type Change = { title: string; send: Send };

  const versions = new Resource(() => ask(api.GET('/api/v1/config/versions')));
  const mayWrite = $derived(session.can('config:write'));
  let shown = $state.raw<Schemas['VersionDetail']>();
  let writing = $state(false);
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

  const show = (id: number) =>
    attempt(async () => {
      done = '';
      shown = await ask(api.GET('/api/v1/config/versions/{id}', { params: { path: { id } } }));
    });

  const edit = () =>
    attempt(async () => {
      done = note = '';
      const id = versions.data?.[0]?.id;
      if (id !== undefined) {
        const params = { path: { id } };
        yaml = (await ask(api.GET('/api/v1/config/versions/{id}', { params }))).yaml;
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
      title: `Restore version ${version}`,
      send: (step) => ask(api.POST('/api/v1/config/rollback', { body: { version, ...step } })),
    });

  function apply(event: SubmitEvent) {
    event.preventDefault();
    const body = { yaml, note };
    void preview({
      title: 'Apply configuration',
      send: (step) => ask(api.POST('/api/v1/config/apply', { body: { ...body, ...step } })),
    });
  }
</script>

<Title text="Configuration" about="Every change becomes a new version that you can go back to.">
  {#if mayWrite}<Button onclick={edit} disabled={busy || !versions.data}>Edit YAML</Button>{/if}
</Title>
{#if done}<Notice kind="success" class="mb-4">{done}</Notice>{/if}
{#if error && !change && !writing}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={versions}>
  {#snippet children(list)}
    <table class="table">
      <thead>
        <tr><th>Version</th><th>Time</th><th>By</th><th>Note</th><th>Manage</th></tr>
      </thead>
      <tbody>
        {#each list as version, index (version.id)}
          <tr>
            <td><strong>#{version.id}</strong>{index === 0 ? ' (active)' : ''}</td>
            <td data-label="Time">{formatTime(version.time)}</td>
            <td data-label="By">{version.actor}</td>
            <td data-label="Note">{version.note}</td>
            <td>
              <div class="flex flex-wrap gap-2">
                <Button variant="outline" disabled={busy} onclick={() => show(version.id)}>View</Button>
                {#if mayWrite && index > 0}
                  <Button variant="outline" disabled={busy} onclick={() => rollback(version.id)}>
                    Restore
                  </Button>
                {/if}
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/snippet}
</Load>

{#if shown}
  <Dialog title={`Version ${shown.version.id}`} onclose={() => (shown = undefined)} drawer>
    <div class="space-y-4">
      <Button
        variant="outline"
        onclick={() =>
          shown && download(`rakitra-waf-${shown.version.id}.yaml`, shown.yaml, 'text/yaml')}
      >
        Export YAML
      </Button>
      <pre class="rounded-control border bg-background p-3 font-mono text-xs/4 whitespace-pre-wrap">{shown.yaml}</pre>
      {#if shown.exceptions.length}
        <h3 class="font-semibold">Exceptions at that time</h3>
        <ul class="list-disc pl-5">
          {#each shown.exceptions as line (line)}<li>{line}</li>{/each}
        </ul>
      {/if}
    </div>
  </Dialog>
{/if}
{#if writing}
  <Dialog title="Edit configuration" onclose={() => (writing = false)} drawer>
    <form onsubmit={apply} class="space-y-4">
      <Field label="YAML">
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
      <Field label="Note" hint="Why you changed it. Shown in the history." bind:value={note} />
      {#if error}
        <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
      {/if}
      <div class="flex justify-end">
        <Button type="submit" disabled={busy}>Review changes</Button>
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

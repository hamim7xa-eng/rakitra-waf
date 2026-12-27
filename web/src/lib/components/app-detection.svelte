<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The part of W09 that belongs to one application, and the modes per endpoint of W06. -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import { modeNames, type Endpoint, type Mode, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';

  type Props = { settings: Settings; rules: Schemas['AppRule'][] };
  let { settings = $bindable(), rules }: Props = $props();
  const modes = Object.entries(modeNames) as [Mode, string][];
  const limits: [keyof Settings['limits'], string][] = [
    ['body_bytes', 'Body (byte)'],
    ['text_bytes', 'Body without files (bytes)'],
    ['url_bytes', 'URL (byte)'],
    ['headers', 'Number of headers'],
    ['header_bytes', 'All headers (bytes)'],
    ['parameters', 'Number of parameters'],
    ['depth', 'JSON and XML depth'],
    ['response_bytes', 'Start of response to inspect (bytes)'],
    ['inspection_ms', 'Inspection time (milliseconds)'],
  ];

  let editing = $state<{ index: number; endpoint: Endpoint; methods: string }>();
  const edit = (index: number, endpoint: Endpoint) => {
    const copy = $state.snapshot(endpoint) as Endpoint;
    editing = { index, endpoint: copy, methods: copy.methods.join(', ') };
  };
  const add = () =>
    edit(settings.endpoints.length, { path: '', methods: [], mode: null, rules: {} });

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (!editing) return;
    const { index, endpoint, methods } = editing;
    endpoint.methods = methods.toUpperCase().split(/[\s,]+/).filter(Boolean);
    settings.endpoints[index] = endpoint;
    editing = undefined;
  }

  function raise(index: number) {
    const [endpoint] = settings.endpoints.splice(index, 1);
    if (endpoint) settings.endpoints.splice(index - 1, 0, endpoint);
  }

  const describe = (endpoint: Endpoint) =>
    [
      ...(endpoint.mode ? [modeNames[endpoint.mode]] : []),
      ...Object.entries(endpoint.rules).map(([id, mode]) => `${id}: ${modeNames[mode]}`),
    ].join(', ');
</script>

<Card class="space-y-4">
  <h2 class="text-section-title font-semibold">Score</h2>
  <Field
    label="Score threshold"
    hint="A request is blocked when the scores of its matching rules reach this number. Lower is stricter."
    type="number"
    min="1"
    required
    class="max-w-md"
    bind:value={settings.threshold}
  />
  <Check
    label="Let requests through when the inspection engine fails"
    hint="Not recommended: attacks that make inspection fail will get through too."
    bind:checked={
      () => settings.on_engine_error === 'pass',
      (pass) => (settings.on_engine_error = pass ? 'pass' : 'reject')
    }
  />
</Card>
<Card>
  <div class="mb-3 flex items-start justify-between gap-4">
    <div>
      <h2 class="text-section-title font-semibold">Per endpoint</h2>
      <p class="text-muted-foreground">Some paths use a different mode. The first match wins.</p>
    </div>
    <Button variant="outline" onclick={add}>+ Endpoint</Button>
  </div>
  {#if settings.endpoints.length === 0}
    <p class="text-muted-foreground">All paths use the application's mode.</p>
  {:else}
    <table class="table">
      <thead><tr><th>Path</th><th>Method</th><th>Mode</th><th>Action</th></tr></thead>
      <tbody>
        {#each settings.endpoints as endpoint, index (index)}
          <tr>
            <td class="font-mono text-xs/5">{endpoint.path}</td>
            <td data-label="Method">{endpoint.methods.join(', ') || 'All'}</td>
            <td data-label="Mode">{describe(endpoint)}</td>
            <td>
              <div class="flex flex-wrap gap-2">
                <Button
                  variant="outline"
                  aria-label="Edit {endpoint.path}"
                  onclick={() => edit(index, endpoint)}>Edit</Button
                >
                {#if index > 0}
                  <Button
                    variant="outline"
                    aria-label="Move {endpoint.path} up"
                    onclick={() => raise(index)}>Move up</Button
                  >
                {/if}
                <Button
                  variant="outline"
                  aria-label="Delete {endpoint.path}"
                  onclick={() => settings.endpoints.splice(index, 1)}>Delete</Button
                >
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</Card>
<Card>
  <h2 class="text-section-title font-semibold">Request limits</h2>
  <p class="mb-3 text-muted-foreground">
    Anything over a limit is not inspected, so Protect mode rejects it.
  </p>
  <div class="grid gap-4 sm:grid-cols-2 md:grid-cols-3">
    {#each limits as [key, label] (key)}
      <Field {label} type="number" min="1" required bind:value={settings.limits[key]} />
    {/each}
  </div>
</Card>

{#if editing}
  <Dialog title="Endpoint" onclose={() => (editing = undefined)}>
    <form onsubmit={save} class="space-y-4">
      <Field
        label="Path"
        hint="End with * to match everything with the same prefix, e.g. /admin/*."
        pattern="/.*"
        required
        bind:value={editing.endpoint.path}
      />
      <Field label="Method" hint="E.g. POST, PUT. Empty means all." bind:value={editing.methods} />
      <Field label="Mode">
        {#snippet control(id)}
          {#if editing}
            <select {id} class="field" bind:value={editing.endpoint.mode}>
              <option value={null}>Same as application</option>
              {#each modes as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          {/if}
        {/snippet}
      </Field>
      <fieldset class="space-y-2">
        <legend class="font-semibold">Mode per rule</legend>
        {#each rules as rule (rule.id)}
          <label class="flex items-center justify-between gap-4">
            <span>{rule.name} <span class="font-mono text-xs/4">{rule.id}</span></span>
            <select
              class="field w-40"
              bind:value={
                () => editing?.endpoint.rules[rule.id] ?? '',
                (mode) => {
                  if (!editing) return;
                  if (mode) editing.endpoint.rules[rule.id] = mode as Mode;
                  else delete editing.endpoint.rules[rule.id];
                }
              }
            >
              <option value="">Same as rule</option>
              {#each modes as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          </label>
        {/each}
      </fieldset>
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={() => (editing = undefined)}>Cancel</Button>
        <Button
          type="submit"
          disabled={!editing.endpoint.mode && Object.keys(editing.endpoint.rules).length === 0}>Save to draft</Button
        >
      </div>
    </form>
  </Dialog>
{/if}

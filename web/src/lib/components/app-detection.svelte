<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The part of W09 that belongs to one application, and the modes per endpoint of W06. -->
<script lang="ts">
  import Gauge from '@lucide/svelte/icons/gauge';
  import Route from '@lucide/svelte/icons/route';
  import Ruler from '@lucide/svelte/icons/ruler';
  import type { Schemas } from '$lib/api/client';
  import { modeNames, type Endpoint, type Mode, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Amount from '$lib/components/ui/amount.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Methods from '$lib/components/ui/methods.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';

  type Props = { settings: Settings; rules: Schemas['AppRule'][] };
  let { settings = $bindable(), rules }: Props = $props();
  const modes = Object.entries(modeNames) as [Mode, string][];
  type Limit = { key: keyof Settings['limits']; label: string; hint?: string };
  const sizes: Limit[] = [
    { key: 'body_bytes', label: 'Whole request', hint: 'Files included. Raise it for large uploads.' },
    { key: 'text_bytes', label: 'Request without files', hint: 'Forms, JSON, and other text.' },
    { key: 'url_bytes', label: 'Web address (URL)' },
    { key: 'header_bytes', label: 'All headers together' },
    { key: 'response_bytes', label: 'Start of an answer', hint: 'Only used by rules that inspect answers.' },
  ];
  const counts: Limit[] = [
    { key: 'headers', label: 'Number of headers' },
    { key: 'parameters', label: 'Number of form fields and parameters' },
    { key: 'depth', label: 'Levels in JSON and XML', hint: 'How deep values may be nested.' },
    { key: 'inspection_ms', label: 'Inspection time in milliseconds' },
  ];

  let editing = $state<{ index: number; endpoint: Endpoint }>();
  const edit = (index: number, endpoint: Endpoint) => {
    const copy = $state.snapshot(endpoint) as Endpoint;
    editing = { index, endpoint: copy };
  };
  const add = () =>
    edit(settings.endpoints.length, { path: '', methods: [], mode: null, rules: {} });

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (!editing) return;
    const { index, endpoint } = editing;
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

<Section
  icon={Gauge}
  title="Sensitivity"
  about="Every rule that matches adds points, usually 5. A request with enough points is an attack."
>
  <Field
    label="Points needed to block"
    hint="Lower is stricter and stops more real visitors by mistake. Higher lets more attacks through. 5 suits most applications."
    type="number"
    min="1"
    required
    class="max-w-md"
    bind:value={settings.threshold}
  />
  <Switch
    label="Let requests through when inspection fails"
    hint="Not recommended. An attack that makes the inspection fail would get through too."
    bind:checked={
      () => settings.on_engine_error === 'pass',
      (pass) => (settings.on_engine_error = pass ? 'pass' : 'reject')
    }
  />
</Section>
<Section
  icon={Route}
  title="Exceptions for some pages"
  about="Be stricter or softer for a part of your application, for example only record on /editor/*. The first line that fits a request counts."
>
  {#snippet action()}
    <Button variant="outline" onclick={add}>+ Page</Button>
  {/snippet}
  {#if settings.endpoints.length === 0}
    <p class="text-muted-foreground">None. Every page uses the mode of the application.</p>
  {:else}
    <ul class="space-y-3">
      {#each settings.endpoints as endpoint, index (index)}
        <li class="flex flex-wrap items-center gap-3 rounded-control border p-4">
          <div class="min-w-0 flex-1 basis-52">
            <p class="font-mono text-xs/5 wrap-anywhere">{endpoint.path}</p>
            <p class="wrap-anywhere text-muted-foreground">
              {endpoint.methods.join(', ') || 'Every method'} · {describe(endpoint)}
            </p>
          </div>
          <div class="flex flex-wrap gap-2">
            {#if index > 0}
              <Button
                variant="ghost"
                aria-label="Move {endpoint.path} up"
                onclick={() => raise(index)}>Move up</Button
              >
            {/if}
            <Button
              variant="outline"
              aria-label="Edit {endpoint.path}"
              onclick={() => edit(index, endpoint)}>Edit</Button
            >
            <Button
              variant="ghost"
              aria-label="Remove {endpoint.path}"
              onclick={() => settings.endpoints.splice(index, 1)}>Remove</Button
            >
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</Section>
<Section
  icon={Ruler}
  title="Largest requests"
  about="What is larger than this cannot be inspected completely, so Protect mode refuses it. Raise a number if real visitors run into it."
>
  <div class="grid gap-4 sm:grid-cols-2">
    {#each sizes as { key, label, hint } (key)}
      <Amount {label} {hint} kind="size" bind:value={settings.limits[key]} />
    {/each}
    {#each counts as { key, label, hint } (key)}
      <Field {label} {hint} type="number" min="1" required bind:value={settings.limits[key]} />
    {/each}
  </div>
</Section>

{#if editing}
  <Dialog title="Exception for a page" onclose={() => (editing = undefined)}>
    <form onsubmit={save} class="space-y-4">
      <Field
        label="Path"
        hint="Starts with /. End with * for everything below it, for example /admin/*."
        placeholder="/admin/*"
        pattern="/.*"
        required
        bind:value={editing.endpoint.path}
      />
      <Methods bind:value={editing.endpoint.methods} />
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
        <legend class="font-semibold">Only for some rules</legend>
        <p class="text-muted-foreground">
          Often better than changing the whole page: switch off just the rule that gets in the way.
        </p>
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
          disabled={!editing.endpoint.mode && Object.keys(editing.endpoint.rules).length === 0}
          >Keep</Button
        >
      </div>
    </form>
  </Dialog>
{/if}

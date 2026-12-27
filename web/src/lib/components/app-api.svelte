<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W26 and W27: GraphQL, gRPC, WebSocket and the schema of the API. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import { modeNames, type Mode, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';

  type Props = { settings: Settings; name: string };
  let { settings = $bindable(), name }: Props = $props();
  const modes = Object.entries(modeNames) as [Mode, string][];
  const graphql = $derived(settings.api?.graphql);
  const grpc = $derived(settings.api?.grpc);
  const websocket = $derived(settings.api?.websocket);
  const schema = $derived(settings.api?.schema);

  type Parts = NonNullable<Settings['api']>;
  const none = (): Parts => ({ graphql: null, grpc: null, schema: null, websocket: null });
  function toggle<K extends keyof Parts>(key: K, on: boolean, fresh: NonNullable<Parts[K]>) {
    const parts = (settings.api ??= none());
    parts[key] = on ? fresh : null;
  }
  const checked = (event: Event) => (event.currentTarget as HTMLInputElement).checked;

  let error = $state('');
  let saved = $state('');
  let learned = $state('');

  async function show() {
    error = saved = '';
    try {
      const document = await ask(
        api.GET('/api/v1/apps/{name}/schema', { params: { path: { name } } }),
      );
      learned = JSON.stringify(document, null, 2);
    } catch (problem) {
      error = message(problem);
    }
  }

  async function approve() {
    error = saved = '';
    try {
      // Checked by the server: the document can hold anything.
      const body = JSON.parse(learned) as never;
      const file = await ask(
        api.POST('/api/v1/apps/{name}/schema/approve', { params: { path: { name } }, body }),
      );
      const parts = (settings.api ??= none());
      parts.schema = {
        learn: parts.schema?.learn ?? false,
        file: file.path,
        mode: 'detect',
      };
      saved = 'Schema saved. Apply your changes to start checking requests against it.';
    } catch (problem) {
      error = message(problem);
    }
  }
</script>

{#snippet mode(value: Mode | undefined, set: (next: Mode) => void)}
  <Field label="Mode" value={value ?? 'detect'}>
    {#snippet control(id)}
      <select
        {id}
        class="field"
        value={value ?? 'detect'}
        onchange={(event) => set(event.currentTarget.value as Mode)}
      >
        {#each modes as [key, label] (key)}<option value={key}>{label}</option>{/each}
      </select>
    {/snippet}
  </Field>
{/snippet}

<Card class="space-y-3">
  <h2 class="text-section-title font-semibold">GraphQL</h2>
  <label class="flex gap-2">
    <input
      type="checkbox"
      checked={!!graphql}
      onchange={(event) =>
        toggle('graphql', checked(event), {
          path: '/graphql',
          max_depth: 10,
          max_complexity: 1000,
          max_batch: 10,
          introspection: true,
          mode: 'detect',
        })}
    />
    Limit GraphQL queries
  </label>
  {#if graphql}
    <div class="grid gap-3 sm:grid-cols-2">
      <Field label="Path" bind:value={graphql.path} />
      {@render mode(graphql.mode, (next) => (graphql.mode = next))}
      <Field label="Depth" type="number" min="1" bind:value={graphql.max_depth} />
      <Field label="Complexity" type="number" min="1" bind:value={graphql.max_complexity} />
      <Field label="Operations per request" type="number" min="1" bind:value={graphql.max_batch} />
      <label class="flex items-center gap-2">
        <input type="checkbox" bind:checked={graphql.introspection} />
        Allow introspection
      </label>
    </div>
  {/if}
</Card>

<Card class="space-y-3">
  <h2 class="text-section-title font-semibold">gRPC and WebSocket</h2>
  <p class="text-muted-foreground">
    gRPC message contents are always inspected. A descriptor also rejects unknown methods.
  </p>
  <label class="flex gap-2">
    <input
      type="checkbox"
      checked={!!grpc}
      onchange={(event) => toggle('grpc', checked(event), { descriptor: null, mode: 'detect' })}
    />
    Check gRPC methods
  </label>
  {#if grpc}
    <div class="grid gap-3 sm:grid-cols-2">
      <Field
        label="Descriptor file on the server (.protoset)"
        bind:value={() => grpc.descriptor ?? '', (file) => (grpc.descriptor = String(file) || null)}
      />
      {@render mode(grpc.mode, (next) => (grpc.mode = next))}
    </div>
  {/if}
  <label class="flex gap-2">
    <input
      type="checkbox"
      checked={!!websocket}
      onchange={(event) => toggle('websocket', checked(event), { max_message_bytes: 65536 })}
    />
    Inspect WebSocket messages
  </label>
  {#if websocket}
    <Field
      label="Largest message size (bytes)"
      type="number"
      min="1"
      bind:value={websocket.max_message_bytes}
    />
  {/if}
</Card>

<Card class="space-y-3">
  <h2 class="text-section-title font-semibold">API schema</h2>
  <label class="flex gap-2">
    <input
      type="checkbox"
      checked={!!schema}
      onchange={(event) => toggle('schema', checked(event), { learn: true, file: null, mode: 'detect' })}
    />
    Learn or enforce a schema
  </label>
  {#if schema}
    <label class="flex gap-2">
      <input type="checkbox" bind:checked={schema.learn} />
      Learn from successful requests
    </label>
    <div class="grid gap-3 sm:grid-cols-2">
      <Field
        label="OpenAPI file on the server"
        hint="Leave empty if you do not want it enforced yet."
        bind:value={() => schema.file ?? '', (file) => (schema.file = String(file) || null)}
      />
      {@render mode(schema.mode, (next) => (schema.mode = next))}
    </div>
    <Button variant="outline" onclick={show}>View what was learned</Button>
    {#if learned}
      <Field label="Review and edit before approving">
        {#snippet control(id)}
          <textarea {id} class="field font-mono" rows="16" bind:value={learned}></textarea>
        {/snippet}
      </Field>
      <Button onclick={approve}>Approve this schema</Button>
    {/if}
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if saved}<Notice kind="success">{saved}</Notice>{/if}
</Card>

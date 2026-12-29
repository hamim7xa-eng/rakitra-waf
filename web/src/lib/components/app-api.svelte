<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W26 and W27: GraphQL, gRPC, WebSocket and the schema of the API. -->
<script lang="ts">
  import Cable from '@lucide/svelte/icons/cable';
  import FileText from '@lucide/svelte/icons/file-text';
  import Network from '@lucide/svelte/icons/network';
  import Webhook from '@lucide/svelte/icons/webhook';
  import { router } from '$lib/router.svelte';
  import type { Settings } from '$lib/apps';
  import ModeChoice from '$lib/components/mode-choice.svelte';
  import Amount from '$lib/components/ui/amount.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';

  type Props = { settings: Settings };
  let { settings = $bindable() }: Props = $props();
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
</script>

<Section
  icon={FileText}
  title="List of allowed addresses"
  about="For an application that is only an API. Compares requests with a list of its addresses and fields (OpenAPI), so that everything else stands out."
>
  {#snippet action()}
    <Switch
      bare
      label="List of allowed addresses"
      checked={!!schema}
      onchange={(on) => toggle('schema', on, { learn: true, file: null, mode: 'detect' })}
    />
  {/snippet}
  {#if schema}
    <Switch
      label="Learn from traffic"
      hint="Remembers addresses and fields of requests that your application answered well."
      bind:checked={schema.learn}
    />
    <p>
      Check and approve what was learned on the page
      <a href="/protection/api" class="link" onclick={router.follow}>API protection</a>.
    </p>
    <Field
      label="File with the list, on the server"
      hint="Filled in when you approve a list. It can also be your own OpenAPI file. Without a file, nothing is compared."
      bind:value={() => schema.file ?? '', (file) => (schema.file = String(file) || null)}
    />
    {#if schema.file}<ModeChoice bind:value={schema.mode} />{/if}
  {/if}
</Section>

<Section
  icon={Network}
  title="GraphQL"
  about="Refuses queries that are so deep or large that they would overload your application."
>
  {#snippet action()}
    <Switch
      bare
      label="GraphQL"
      checked={!!graphql}
      onchange={(on) =>
        toggle('graphql', on, {
          path: '/graphql',
          max_depth: 10,
          max_complexity: 1000,
          max_batch: 10,
          introspection: true,
          mode: 'detect',
        })}
    />
  {/snippet}
  {#if graphql}
    <ModeChoice bind:value={graphql.mode} />
    <div class="grid gap-4 sm:grid-cols-2">
      <Field label="Address of GraphQL" required bind:value={graphql.path} />
      <Field
        label="Levels"
        hint="How deep a query may be nested."
        type="number"
        min="1"
        required
        bind:value={graphql.max_depth}
      />
      <Field
        label="Complexity"
        hint="How much a query may ask for in total."
        type="number"
        min="1"
        required
        bind:value={graphql.max_complexity}
      />
      <Field
        label="Queries per request"
        type="number"
        min="1"
        required
        bind:value={graphql.max_batch}
      />
    </div>
    <Switch
      label="Allow introspection"
      hint="Lets tools ask for a list of everything in your API. Attackers use that too, so turn it off for a public website."
      bind:checked={graphql.introspection}
    />
  {/if}
</Section>

<Section
  icon={Webhook}
  title="gRPC"
  about="The contents of gRPC messages are always inspected. Turn this on to also check which methods are called."
>
  {#snippet action()}
    <Switch
      bare
      label="gRPC"
      checked={!!grpc}
      onchange={(on) => toggle('grpc', on, { descriptor: null, mode: 'detect' })}
    />
  {/snippet}
  {#if grpc}
    <ModeChoice bind:value={grpc.mode} />
    <Field
      label="Descriptor file on the server (.protoset)"
      hint="Describes your service. With it, methods that do not exist are refused."
      bind:value={() => grpc.descriptor ?? '', (file) => (grpc.descriptor = String(file) || null)}
    />
  {/if}
</Section>

<Section
  icon={Cable}
  title="WebSocket messages"
  about="Also inspects the messages after a WebSocket connection has been made."
>
  {#snippet action()}
    <Switch
      bare
      label="WebSocket messages"
      checked={!!websocket}
      onchange={(on) => toggle('websocket', on, { max_message_bytes: 65536 })}
    />
  {/snippet}
  {#if websocket}
    <div class="max-w-md">
      <Amount label="Largest message" kind="size" bind:value={websocket.max_message_bytes} />
    </div>
  {/if}
</Section>

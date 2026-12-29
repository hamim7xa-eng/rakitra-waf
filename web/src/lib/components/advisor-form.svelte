<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Building from '@lucide/svelte/icons/building-2';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import Send from '@lucide/svelte/icons/send';
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
  import type { Provider } from '$lib/advisor.svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AdvisorFacts from '$lib/components/advisor-facts.svelte';
  import Review, { type Send as Step } from '$lib/components/review.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Count from '$lib/components/ui/count.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import { formatNumber } from '$lib/format';

  type Props = { found: Schemas['AdvisorState']; refresh: () => Promise<void> };
  let { found, refresh }: Props = $props();
  const OTHER = 'other';
  // What is typed stays when the state is loaded again.
  const start = untrack(() => found);
  const models = (id?: Provider | null) =>
    found.providers.find((item) => item.id === id)?.models.map((model) => model.id) ?? [];

  let enabled = $state(start.enabled);
  let chosen = $state<Provider | null>(start.provider ?? null);
  let key = $state('');
  let replacing = $state(false);
  let model = $state(
    untrack(() => (start.model && !models(start.provider).includes(start.model) ? OTHER : start.model)),
  );
  let otherModel = $state(start.model);
  let project = $state(start.project ?? '');
  let region = $state(start.region ?? '');
  let perDay = $state(start.questions_per_day);
  let viewers = $state(start.viewers_may_ask);
  let marked = $state(start.send_marked_values);

  let plan = $state.raw<Schemas['Plan']>();
  let example = $state.raw<Schemas['Facts'] | null>();
  let busy = $state<'test' | 'save' | 'example'>();
  let error = $state('');
  let done = $state('');
  let tested = $state('');

  const provider = $derived(found.providers.find((item) => item.id === chosen));
  const google = $derived(chosen === 'google_vertex');
  // A key only belongs to the company it was made at.
  const hasKey = $derived(found.key && found.provider === chosen);
  const asksKey = $derived(!hasKey || replacing);
  const keyPages: Record<Provider, string> = {
    openai: 'platform.openai.com',
    anthropic: 'platform.claude.com',
    google_vertex: 'console.cloud.google.com',
    deepseek: 'platform.deepseek.com',
  };

  function choose(id: Provider) {
    chosen = id;
    key = tested = error = '';
    replacing = false;
    model = found.provider === id && models(id).includes(found.model) ? found.model : (models(id)[0] ?? OTHER);
  }

  const body = (step: { dry_run: boolean; accept_loosening: boolean }) => ({
    enabled,
    // Turning it off keeps the rest as it is.
    provider: chosen ?? 'openai',
    model: (model === OTHER ? otherModel : model).trim(),
    key: (asksKey && key.trim()) || null,
    project: (google && project.trim()) || null,
    region: (google && region.trim()) || null,
    questions_per_day: Number(perDay),
    viewers_may_ask: viewers,
    send_marked_values: marked,
    ...step,
  });
  const send: Step = (step) => ask(api.POST('/api/v1/advisor', { body: body(step) }));

  async function attempt(what: NonNullable<typeof busy>, work: () => Promise<void>) {
    busy = what;
    error = done = tested = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = undefined;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    return attempt('save', async () => {
      plan = await send({ dry_run: true, accept_loosening: false });
    });
  }

  const test = () =>
    attempt('test', async () => {
      const settings = body({ dry_run: false, accept_loosening: false });
      tested = (await ask(api.POST('/api/v1/advisor/test', { body: settings }))).message;
    });

  const showExample = () =>
    attempt('example', async () => {
      const search = {
        action: null,
        after: null,
        app: null,
        category: null,
        client: null, incident: null,
        country: null,
        limit: 1,
        rule: null,
        since_hours: null,
      };
      const [event] = await ask(api.POST('/api/v1/events/search', { body: search }));
      const body = { question: 'event', event: event?.id };
      example = event ? await ask(api.POST('/api/v1/advisor/facts', { body })) : null;
    });

  async function saved(text: string) {
    done = text;
    key = '';
    replacing = false;
    await refresh();
  }
</script>

<form onsubmit={save} class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  {#if found.enabled && !found.key}
    <Verdict
      look="danger"
      title="The API key cannot be read"
      text="Nobody can ask the Advisor now. Enter the key again below."
    />
  {:else if found.enabled}
    <Verdict
      look="good"
      title="The Advisor is on"
      text={`${formatNumber(found.questions_left)} of ${formatNumber(found.questions_per_day)} questions are left today. The button is on every event, and on “Blocked by mistake?”.`}
    />
  {/if}
  <Section
    icon={Building}
    title="Use a language model"
    about="It runs at a company that you choose, with your own account there. You pay that company for each question. Nothing is sent before you turn this on, and only when someone asks."
  >
    {#snippet action()}
      <Switch label="Use a language model" bare bind:checked={enabled} />
    {/snippet}
    {#if enabled}
      <fieldset>
        <legend class="mb-2 font-semibold">Which company?</legend>
        <div class="grid gap-3 md:grid-cols-2">
          {#each found.providers as item (item.id)}
            <Option
              icon={Building}
              name="advisor-provider"
              title={item.name}
              text={`Training with your data: ${item.training.charAt(0).toLowerCase()}${item.training.slice(1)}.`}
              checked={chosen === item.id}
              onselect={() => choose(item.id)}
            />
          {/each}
        </div>
      </fieldset>
      {#if provider?.warning}<Notice kind="warning">{provider.warning}</Notice>{/if}
    {/if}
  </Section>

  {#if enabled && provider}
    <Section
      icon={KeyRound}
      title={`Your account at ${provider.name}`}
      about={`Make a separate key for this at ${keyPages[provider.id]}, and set a spending limit there.`}
    >
      {#snippet action()}
        {#if hasKey && !replacing}
          <Button variant="outline" onclick={() => (replacing = true)}>Replace the key</Button>
        {/if}
      {/snippet}
      {#if !asksKey}
        <p class="font-semibold text-success">✓ An API key is stored</p>
      {:else if google}
        <Field
          label="Key of a service account"
          hint="The whole content of the JSON file. The account only needs the role Vertex AI User."
        >
          {#snippet control(id)}
            <textarea
              {id}
              class="field min-h-28 font-mono text-xs/5"
              autocomplete="off"
              spellcheck="false"
              required
              aria-describedby="{id}-hint"
              bind:value={key}
            ></textarea>
          {/snippet}
        </Field>
      {:else}
        <Field
          label="API key"
          hint="Stored in a file that only this service can read. It is never shown again."
          type="password"
          autocomplete="off"
          required
          bind:value={key}
        />
      {/if}
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label="Model" hint="“Not tested” means that we did not measure how good its answers are.">
          {#snippet control(id)}
            <select {id} class="field" aria-describedby="{id}-hint" bind:value={model}>
              {#each provider.models as item (item.id)}
                <option value={item.id}>{item.id}{item.tested ? '' : ' (not tested)'}</option>
              {/each}
              <option value={OTHER}>Another model…</option>
            </select>
          {/snippet}
        </Field>
        {#if model === OTHER}
          <Field label="Name of the model" required autocomplete="off" bind:value={otherModel} />
        {/if}
        {#if google}
          <Field
            label="Region"
            hint="For example europe-west4. Your data is processed there."
            required
            autocomplete="off"
            bind:value={region}
          />
          <Field
            label="Project"
            hint="Empty means the project of the key."
            autocomplete="off"
            bind:value={project}
          />
        {/if}
      </div>
      {#if tested}<Notice kind="success">{tested}</Notice>{/if}
      <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
        <Button variant="outline" disabled={Boolean(busy)} onclick={test}>
          {busy === 'test' ? 'Testing…' : 'Test the connection'}
        </Button>
        <p class="text-muted-foreground">Sends one fixed sentence, and no data of yours.</p>
      </div>
    </Section>

    <Section
      icon={SlidersHorizontal}
      title="Limits"
      about="The limit is for everyone together, so that the costs stay under control."
    >
      <Count label="Questions per day" unit="questions" max={10000} bind:value={perDay} />
      <Switch
        label="Viewers may ask too"
        hint="Otherwise only Operators and Admins. Everyone only gets answers about what they may see."
        bind:checked={viewers}
      />
      <Switch
        label="Send the value that a rule matched"
        hint="Without passwords, email addresses, card numbers, and the like. When this is off, answers are less certain."
        bind:checked={marked}
      />
    </Section>

    <Section
      icon={Send}
      title="What leaves this server"
      about="Only facts about the event someone asks about. Sensitive data is replaced on this server first."
    >
      <dl class="grid gap-x-6 gap-y-3 sm:grid-cols-[auto_1fr]">
        {#each [['Goes to', `${provider.name}, ${provider.host.replace('REGION', region.trim() || 'REGION')}`], ['Training', provider.training], ['Kept', provider.kept], ['Stored in', provider.place], ['Replaced first', 'Values of parameters and forms, headers, cookies, IPs, domains, application names, people, tokens, and card numbers']] as [label, text] (label)}
          <div class="contents">
            <dt class="text-muted-foreground max-sm:-mb-2">{label}</dt>
            <dd class="wrap-anywhere">{text}</dd>
          </div>
        {/each}
      </dl>
      <p class="text-xs/5 text-muted-foreground">
        What {provider.name} says, read on {provider.read_on}. It can have changed, and your contract
        may say something else.
        <a href={provider.source} target="_blank" rel="noreferrer" class="underline underline-offset-2"
          >Read it at {provider.name}</a
        >
      </p>
      <div>
        <Button variant="outline" disabled={Boolean(busy)} onclick={showExample}>
          See an example
        </Button>
        {#if example}
          <p class="my-3 text-muted-foreground">
            This is what would be sent about your newest event. Nothing was sent now.
          </p>
          <AdvisorFacts {...example} />
        {:else if example === null}
          <p class="mt-3 text-muted-foreground">There are no events yet to show an example of.</p>
        {/if}
      </div>
    </Section>
  {/if}
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  {#if enabled || found.enabled}
    <div class="flex justify-end">
      <Button type="submit" disabled={Boolean(busy) || (enabled && !provider)}>Review and save</Button>
    </div>
  {/if}
</form>

{#if plan}
  <Review
    title="AI Advisor"
    {plan}
    {send}
    consent={{
      title: 'What you agree to:',
      accept: `I agree that this data goes to ${provider?.name}`,
    }}
    onclose={() => (plan = undefined)}
    ondone={saved}
  />
{/if}

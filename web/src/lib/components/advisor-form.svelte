<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Building from '@lucide/svelte/icons/building-2';
  import MessagesSquare from '@lucide/svelte/icons/messages-square';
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
  import { formatNumber, lower } from '$lib/format';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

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
  let chats = $state(start.chat.mode !== 'off');
  let chatPerDay = $state(start.chat.messages_per_day);
  let chatPerPerson = $state(start.chat.messages_per_person);
  let chatDays = $state(start.chat.keep_days);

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
    chat: {
      mode: chats ? ('look' as const) : ('off' as const),
      messages_per_day: Number(chatPerDay),
      messages_per_person: Number(chatPerPerson),
      keep_days: Number(chatDays),
    },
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
      tested = said((await ask(api.POST('/api/v1/advisor/test', { body: settings }))).message);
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
      title={t('The API key cannot be read')}
      text={t('Nobody can ask the Advisor now. Enter the key again below.')}
    />
  {:else if found.enabled}
    <Verdict
      look="good"
      title={t('The Advisor is on')}
      text={t('{questions_left} of {questions_per_day} questions are left today. The button is on every event, and on “Blocked by mistake?”.', { questions_left: formatNumber(found.questions_left), questions_per_day: formatNumber(found.questions_per_day) })}
    />
  {/if}
  <Section
    icon={Building}
    title={t('Use a language model')}
    about={t('It runs at a company that you choose, with your own account there. You pay that company for each question. Nothing is sent before you turn this on, and only when someone asks.')}
  >
    {#snippet action()}
      <Switch label={t('Use a language model')} bare bind:checked={enabled} />
    {/snippet}
    {#if enabled}
      <fieldset>
        <legend class="mb-2 font-semibold">{t('Which company?')}</legend>
        <div class="grid gap-3 md:grid-cols-2">
          {#each found.providers as item (item.id)}
            <Option
              icon={Building}
              name="advisor-provider"
              title={item.name}
              text={t('Training with your data: {answer}.', {
                answer: lower(said(item.training)),
              })}
              checked={chosen === item.id}
              onselect={() => choose(item.id)}
            />
          {/each}
        </div>
      </fieldset>
      {#if provider?.warning}<Notice kind="warning">{said(provider.warning)}</Notice>{/if}
    {/if}
  </Section>

  {#if enabled && provider}
    <Section
      icon={KeyRound}
      title={t('Your account at {name}', { name: provider.name })}
      about={t('Make a separate key for this at {value}, and set a spending limit there.', { value: keyPages[provider.id] })}
    >
      {#snippet action()}
        {#if hasKey && !replacing}
          <Button variant="outline" onclick={() => (replacing = true)}>{t('Replace the key')}</Button>
        {/if}
      {/snippet}
      {#if !asksKey}
        <p class="font-semibold text-success">{t('✓ An API key is stored')}</p>
      {:else if google}
        <Field
          label={t('Key of a service account')}
          hint={t('The whole content of the JSON file. The account only needs the role Vertex AI User.')}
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
          label={t('API key')}
          hint={t('Stored in a file that only this service can read. It is never shown again.')}
          type="password"
          autocomplete="off"
          required
          bind:value={key}
        />
      {/if}
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label={t('Model')} hint={t('“Not tested” means that we did not measure how good its answers are.')}>
          {#snippet control(id)}
            <select {id} class="field" aria-describedby="{id}-hint" bind:value={model}>
              {#each provider.models as item (item.id)}
                <option value={item.id}>{item.id}{item.tested ? '' : t(' (not tested)')}</option>
              {/each}
              <option value={OTHER}>{t('Another model…')}</option>
            </select>
          {/snippet}
        </Field>
        {#if model === OTHER}
          <Field label={t('Name of the model')} required autocomplete="off" bind:value={otherModel} />
        {/if}
        {#if google}
          <Field
            label={t('Region')}
            hint={t('For example europe-west4. Your data is processed there.')}
            required
            autocomplete="off"
            bind:value={region}
          />
          <Field
            label={t('Project')}
            hint={t('Empty means the project of the key.')}
            autocomplete="off"
            bind:value={project}
          />
        {/if}
      </div>
      {#if tested}<Notice kind="success">{tested}</Notice>{/if}
      <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
        <Button variant="outline" disabled={Boolean(busy)} onclick={test}>
          {busy === 'test' ? t('Testing…') : t('Test the connection')}
        </Button>
        <p class="text-muted-foreground">{t('Sends one fixed sentence, and no data of yours.')}</p>
      </div>
    </Section>

    <Section
      icon={SlidersHorizontal}
      title={t('Limits')}
      about={t('The limit is for everyone together, so that the costs stay under control.')}
    >
      <Count label={t('Questions per day')} unit={t('questions')} max={10000} bind:value={perDay} />
      <Switch
        label={t('Viewers may ask too')}
        hint={t('Otherwise only Operators and Admins. Everyone only gets answers about what they may see.')}
        bind:checked={viewers}
      />
      <Switch
        label={t('Send the value that a rule matched')}
        hint={t('Without passwords, email addresses, card numbers, and the like. When this is off, answers are less certain.')}
        bind:checked={marked}
      />
    </Section>

    <Section
      icon={MessagesSquare}
      title={t('AI chat')}
      about={t('People ask in their own words what happened, and it looks things up for them. It only sees what the person may see, and it cannot change anything. This is a choice of its own.')}
    >
      {#snippet action()}
        <Switch label={t('AI chat')} bare bind:checked={chats} />
      {/snippet}
      {#if chats}
        <p class="text-muted-foreground">
          {t('What someone writes is masked, and then goes to {name} with the facts that are looked up. Masking can miss something private in free text, so ask people not to write personal data.', { name: provider.name })}
        </p>
        <div class="grid gap-4 sm:grid-cols-3">
          <Count label={t('Messages per day')} unit={t('messages')} max={10000} bind:value={chatPerDay} />
          <Count label={t('For one person')} unit={t('messages')} max={10000} bind:value={chatPerPerson} />
          <Count label={t('Keep conversations')} unit={t('days')} max={365} bind:value={chatDays} />
        </div>
        <p class="text-muted-foreground">
          {t('Operators and Admins can chat. Only the person who asked can read a conversation. It is never kept longer than events.')}
        </p>
      {/if}
    </Section>

    <Section
      icon={Send}
      title={t('What leaves this server')}
      about={t('Only facts about what someone asks. Sensitive data is replaced on this server first.')}
    >
      <dl class="grid gap-x-6 gap-y-3 sm:grid-cols-[auto_1fr]">
        {#each [[t('Goes to'), `${provider.name}, ${provider.host.replace('REGION', region.trim() || 'REGION')}`], [t('Training'), said(provider.training)], [t('Kept'), said(provider.kept)], [t('Stored in'), said(provider.place)], [t('Replaced first'), t('Values of parameters and forms, headers, cookies, IPs, domains, application names, people, tokens, and card numbers')]] as [label, text] (label)}
          <div class="contents">
            <dt class="text-muted-foreground max-sm:-mb-2">{label}</dt>
            <dd class="wrap-anywhere">{text}</dd>
          </div>
        {/each}
      </dl>
      <p class="text-xs/5 text-muted-foreground">
        {t('What {name} says, read on {date}. It can have changed, and your contract may say something else.', { name: provider.name, date: provider.read_on })}
        <a href={provider.source} target="_blank" rel="noreferrer" class="underline underline-offset-2">{t('Read it at {name}', { name: provider.name })}</a>
      </p>
      <div>
        <Button variant="outline" disabled={Boolean(busy)} onclick={showExample}>
          {t('See an example')}
        </Button>
        {#if example}
          <p class="my-3 text-muted-foreground">
            {t('This is what would be sent about your newest event. Nothing was sent now.')}
          </p>
          <AdvisorFacts {...example} />
        {:else if example === null}
          <p class="mt-3 text-muted-foreground">{t('There are no events yet to show an example of.')}</p>
        {/if}
      </div>
    </Section>
  {/if}
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  {#if enabled || found.enabled}
    <div class="flex justify-end">
      <Button type="submit" disabled={Boolean(busy) || (enabled && !provider)}>{t('Review and save')}</Button>
    </div>
  {/if}
</form>

{#if plan}
  <Review
    title={t('AI Advisor')}
    {plan}
    {send}
    consent={{
      title: t('What you agree to:'),
      accept: t('I agree that this data goes to {name}', { name: provider?.name }),
    }}
    onclose={() => (plan = undefined)}
    ondone={saved}
  />
{/if}

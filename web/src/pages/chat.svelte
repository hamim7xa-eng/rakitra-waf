<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W38. The AI chat only reads. Text of a model is always shown as text, never as HTML. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import Eye from '@lucide/svelte/icons/eye';
  import PanelRight from '@lucide/svelte/icons/panel-right';
  import ListChecks from '@lucide/svelte/icons/list-checks';
  import Lock from '@lucide/svelte/icons/lock';
  import ShieldAlert from '@lucide/svelte/icons/shield-alert';
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import Square from '@lucide/svelte/icons/square';
  import SquarePen from '@lucide/svelte/icons/square-pen';
  import UserCheck from '@lucide/svelte/icons/user-check';
  import Waypoints from '@lucide/svelte/icons/waypoints';
  import { advisor } from '$lib/advisor.svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { chat } from '$lib/chat.svelte';
  import AdvisorFacts from '$lib/components/advisor-facts.svelte';
  import ChatHistory from '$lib/components/chat-history.svelte';
  import ChatMessage from '$lib/components/chat-message.svelte';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Confirm from '$lib/components/ui/confirm.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { layout } from '$lib/layout.svelte';
  import { router } from '$lib/router.svelte';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';
  import { formatTime, nextDay } from '$lib/format';

  const LONGEST = 2000;
  const id = $props.id();
  const examples = [
    {
      icon: ShieldAlert,
      title: t('Find what got through'),
      text: t('Which attacks were not blocked this week?'),
    },
    {
      icon: Waypoints,
      title: t('Follow an attacker'),
      text: t('Which visitor went the furthest, and what did they do step by step?'),
    },
    {
      icon: UserCheck,
      title: t('Protect real visitors'),
      text: t('Are real visitors stopped by mistake?'),
    },
    { icon: ListChecks, title: t('Know what to do'), text: t('What should I look at first?') },
  ];
  const next = [t('Show me step by step what happened'), t('Was anything not blocked?'), t('What can I do about it?')];

  let list = $state.raw<Schemas['ChatSummary'][]>();
  let current = $state.raw<Schemas['Chat']>();
  let preview = $state.raw<Schemas['ChatPreview']>();
  let sent = $state.raw<Schemas['ChatMessage']>();
  let deleting = $state.raw<Schemas['ChatSummary']>();
  let event = $state('');
  let history = $state(false);
  let busy = $state(false);
  let ready = $state(false);
  let error = $state('');
  let scroller = $state<HTMLElement>();
  let box = $state<HTMLTextAreaElement>();
  const shown = $state<Record<number, ReturnType<typeof ChatMessage>>>({});
  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;

  const settings = $derived(advisor.state?.chat);
  const may = $derived(Boolean(settings?.on && settings.may_chat));
  const last = $derived(current?.messages.at(-1));
  const thinking = $derived(last?.state === 'thinking');
  const text = $derived(chat.draft.trim());
  const long = $derived([...text].length > LONGEST);
  const closed = $derived(Boolean(current && current.state !== 'open'));
  const able = $derived(
    Boolean(text) && !long && !busy && !thinking && settings?.messages_left !== 0,
  );
  const company = $derived(
    advisor.state?.providers.find((item) => item.id === advisor.state?.provider)?.name ??
      t('The company'),
  );

  const at = (chat: string) => ({ params: { path: { id: chat } } });

  onMount(() => {
    void begin();
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });

  async function begin() {
    await Promise.all([advisor.load(), refresh()]);
    const wanted = chat.id;
    if (wanted && !gone) await open(wanted);
    ready = true;
    void focus();
  }

  async function focus() {
    await tick();
    // A phone would open its keyboard.
    if (matchMedia('(pointer: fine)').matches) box?.focus();
  }

  /** Beside the conversation when there is room, and otherwise over it. */
  function showConversations() {
    if (matchMedia('(min-width: 64rem)').matches) layout.toggleConversations();
    else history = true;
  }

  /** Only fills it in. The person still sends it. */
  function suggest(question: string) {
    chat.draft = question;
    preview = undefined;
    box?.focus();
  }

  async function refresh() {
    try {
      list = await ask(api.GET('/api/v1/advisor/chats'));
    } catch (problem) {
      error = message(problem);
    }
  }

  async function show(next: Schemas['Chat']) {
    if (gone) return;
    const same = current?.id === next.id;
    const longer = !same || next.messages.length !== current?.messages.length;
    const answered = same && thinking && next.messages.at(-1)?.state !== 'thinking';
    // Someone who reads further up is not pulled down.
    const follows = !scroller || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
    current = next;
    chat.id = next.id;
    clearTimeout(timer);
    if (next.messages.at(-1)?.state === 'thinking') timer = setTimeout(() => look(next.id), 1000);
    if (longer || follows) {
      await tick();
      // A long answer is read from its beginning.
      if (answered) scroller?.querySelector(':scope > ol > li:last-child')?.scrollIntoView({ block: 'start' });
      else if (scroller) scroller.scrollTop = scroller.scrollHeight;
    }
  }

  async function look(number: string) {
    try {
      const found = await ask(api.GET('/api/v1/advisor/chats/{id}', at(number)));
      // Another one was opened in the meantime.
      if (chat.id === number) await show(found);
    } catch (problem) {
      if (chat.id === number && !gone) error = message(problem);
    }
  }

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

  const open = (number: string) =>
    attempt(async () => {
      clearTimeout(timer);
      preview = undefined;
      history = false;
      if (number !== current?.id) current = undefined;
      chat.id = number;
      await show(await ask(api.GET('/api/v1/advisor/chats/{id}', at(number))));
    });

  function fresh() {
    clearTimeout(timer);
    chat.start();
    current = preview = undefined;
    history = false;
    error = '';
    void focus();
  }

  const send = () =>
    attempt(async () => {
      const body = { text };
      const found = current
        ? await ask(api.POST('/api/v1/advisor/chats/{id}', { ...at(current.id), body }))
        : await ask(api.POST('/api/v1/advisor/chats', { body }));
      chat.draft = '';
      preview = undefined;
      await show(found);
      void refresh();
      void advisor.load();
    });

  const stop = () =>
    attempt(async () => {
      if (current) await show(await ask(api.POST('/api/v1/advisor/chats/{id}/stop', at(current.id))));
    });

  const see = () =>
    attempt(async () => {
      const body = { text, chat: current?.id ?? null };
      preview = await ask(api.POST('/api/v1/advisor/chat-preview', { body }));
    });

  async function remove() {
    if (!deleting) return;
    await ask(api.POST('/api/v1/advisor/chats/{id}/delete', at(deleting.id)));
    if (deleting.id === chat.id) fresh();
    await refresh();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (able) void send();
  }

  function key(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    if (able) void send();
  }

  /** Opens a fact where it was looked up, which can be at an earlier message. */
  function point(number: number) {
    const owner = current?.messages.find((item) => item.facts.some((fact) => fact.number === number));
    if (owner) void shown[owner.number]?.reveal(number);
  }
</script>

{#snippet conversations()}
  <ChatHistory
    {list}
    current={chat.id}
    onnew={may ? fresh : undefined}
    onopen={open}
    ondelete={(item) => (deleting = item)}
    keepDays={settings?.keep_days}
  />
{/snippet}

<div class="flex h-full min-h-0">
  <section aria-label={t('Conversation')} class="flex min-w-0 flex-1 flex-col">
    <div class="flex min-h-14 shrink-0 items-center gap-1 border-b px-3 md:px-6">
      <h1 class="min-w-0 flex-1 truncate px-1 font-semibold">{current?.title || t('AI chat')}</h1>
      {#if may}
        <Button variant="ghost" class="px-2.5" aria-label={t('New chat')} onclick={fresh}>
          <SquarePen class="size-4.5" aria-hidden="true" />
        </Button>
      {/if}
      <p
        class="hidden items-center gap-1.5 rounded-full border bg-card px-3 py-1 text-xs/5 text-muted-foreground sm:flex"
      >
        <Lock class="size-3.5" aria-hidden="true" />{t('Only looks, changes nothing')}
      </p>
      <Button
        variant="ghost"
        class="px-2.5 font-normal"
        aria-label={t('Your conversations')}
        title={t('Your conversations')}
        aria-expanded={history || layout.conversations}
        onclick={showConversations}
      >
        <PanelRight class="size-4.5" aria-hidden="true" />
      </Button>
    </div>

    <div bind:this={scroller} class="relative min-h-0 flex-1 overflow-y-auto">
      {#if current}
        <ol class="mx-auto max-w-3xl space-y-10 px-4 py-6 md:px-6 md:py-8">
          {#each current.messages as item (`${current.id}-${item.number}`)}
            <ChatMessage
              bind:this={shown[item.number]}
              {item}
              {id}
              names={current.names}
              last={item === last}
              onevent={(code) => (event = code)}
              onsent={() => (sent = item)}
              onfact={point}
              onagain={may && !closed && item === last ? () => suggest(item.text) : undefined}
            />
          {/each}
        </ol>
      {:else if ready}
        <div class="mx-auto flex min-h-full max-w-3xl flex-col justify-center px-4 py-8 md:px-6">
          <span
            class="mb-5 grid size-14 place-items-center rounded-panel bg-primary text-primary-foreground"
            aria-hidden="true"
          >
            <Sparkles class="size-7" />
          </span>
          {#if may}
            <h2 class="text-page-title font-semibold">{t('What do you want to know?')}</h2>
            <p class="mt-2 max-w-xl text-[15px]/6 text-muted-foreground">
              {t('Ask in your own words. It looks things up on this server, shows every step, and explains what it found.')}
            </p>
            <ul class="mt-8 grid gap-3 sm:grid-cols-2">
              {#each examples as { icon: Icon, title, text } (title)}
                <li class="arrive">
                  <button
                    type="button"
                    class="flex h-full w-full gap-3 rounded-card border bg-card p-4 text-left transition-colors hover:border-brand"
                    onclick={() => suggest(text)}
                  >
                    <Icon class="mt-0.5 size-5 shrink-0 text-brand" aria-hidden="true" />
                    <span>
                      <span class="block font-semibold">{title}</span>
                      <span class="block text-muted-foreground">{text}</span>
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {:else if settings && !settings.on}
            <h2 class="text-page-title font-semibold">{t('The AI chat is off')}</h2>
            <p class="mt-2 max-w-xl text-[15px]/6 text-muted-foreground">
              {t('Ask in your own words what happened on your websites, and get an answer that shows its facts. Nothing is sent while it is off.')}
              {#if !session.can('config:write')}{t('An admin can turn it on in the settings.')}{/if}
            </p>
            {#if session.can('config:write')}
              <a
                href="/settings/advisor"
                class="mt-6 inline-flex min-h-10 items-center self-start rounded-control bg-primary px-4 font-semibold text-primary-foreground hover:bg-primary/90"
                onclick={router.follow}>{t('Open the settings')}</a
              >
            {/if}
          {/if}
        </div>
      {:else if !error}
        <p role="status" class="p-8 text-muted-foreground">{t('Loading…')}</p>
      {/if}
    </div>

    <div class="mx-auto w-full max-w-3xl shrink-0 space-y-3 px-4 pt-2 pb-3 md:px-6">
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      {#if closed}
        <Notice kind="info">
          <div class="flex flex-wrap items-center gap-3">
            <p class="min-w-0 flex-1 basis-56">
              {current?.state === 'full'
                ? t('This conversation is full.')
                : t('A conversation ends after 24 hours.')}
              {t('Start a new one to ask more.')}
            </p>
            {#if may}<Button variant="outline" onclick={fresh}>{t('Start a new one')}</Button>{/if}
          </div>
        </Notice>
      {:else if may && settings}
        {#if last?.state === 'done' && !text}
          <ul class="flex gap-2 overflow-x-auto pb-1" aria-label={t('Ideas for your next question')}>
            {#each next as question (question)}
              <li>
                <button
                  type="button"
                  class="rounded-full border bg-card px-3 py-1.5 text-xs/5 whitespace-nowrap hover:border-brand hover:text-brand"
                  onclick={() => suggest(question)}>{question}</button
                >
              </li>
            {/each}
          </ul>
        {/if}
        {#if preview}
          <div class="max-h-[35dvh] space-y-3 overflow-y-auto rounded-card border bg-card p-4">
            <p class="text-muted-foreground">
              {t('This would be sent, with what it looks at. Nothing was sent now. Names of colleagues and of other applications are replaced too, also where this does not show it.')}
            </p>
            <p class="font-mono text-xs/5 wrap-anywhere">{preview.sent}</p>
            <AdvisorFacts facts={[]} names={preview.names} />
          </div>
        {/if}
        <form
          onsubmit={submit}
          class="rounded-panel border border-muted-foreground bg-card shadow-sm focus-within:border-brand"
        >
          <label for="{id}-text" class="sr-only">{t('Your question')}</label>
          <textarea
            bind:this={box}
            id="{id}-text"
            rows="1"
            class="field-sizing-content block max-h-48 min-h-12 w-full resize-none bg-transparent px-4 pt-3.5 pb-1 text-[15px]/6 outline-none placeholder:text-muted-foreground"
            placeholder={current ? t('Ask something else…') : t('Ask about an attack, a visitor, or your settings…')}
            aria-describedby="{id}-hint"
            bind:value={chat.draft}
            onkeydown={key}
            oninput={() => (preview = undefined)}
          ></textarea>
          <div class="flex items-center gap-2 p-2">
            <Button
              variant="ghost"
              class="min-h-9 gap-1.5 px-2 text-xs/5 font-normal text-muted-foreground"
              disabled={busy || !text || long}
              onclick={see}
            >
              <Eye class="size-4" aria-hidden="true" />{t('See what is sent')}
            </Button>
            <span class="ml-auto hidden truncate text-xs/5 text-muted-foreground sm:block">
              {t('{company} · {messages_left} left today', { company, messages_left: settings.messages_left })}
            </span>
            {#if thinking}
              <Button
                class="ml-auto size-9 min-h-9 rounded-full p-0 sm:ml-0"
                aria-label={t('Stop')}
                title={t('Stop')}
                disabled={busy}
                onclick={stop}
              >
                <Square class="size-3.5 fill-current" aria-hidden="true" />
              </Button>
            {:else}
              <Button
                type="submit"
                class="ml-auto size-9 min-h-9 rounded-full p-0 sm:ml-0"
                aria-label={t('Send')}
                title={t('Send')}
                disabled={!able}
              >
                <ArrowUp class="size-4.5" aria-hidden="true" />
              </Button>
            {/if}
          </div>
        </form>
        {#if long}
          <p class="text-danger" role="alert">{t('A message can have {LONGEST} characters.', { LONGEST })}</p>
        {:else if settings.messages_left === 0}
          <p class="text-warning" role="status">
            {t('All messages of today were sent. You can go on after {time}.', { time: formatTime(nextDay()) })}
          </p>
        {/if}
        <p id="{id}-hint" class="text-center text-xs/5 text-muted-foreground">
          {t('The AI can be wrong. IPs, names, and secrets are replaced before anything goes to {company}, but this can miss something, so do not write personal data.', { company })}
        </p>
      {/if}
    </div>
  </section>

  {#if layout.conversations}
    <aside aria-label={t('Your conversations')} class="hidden w-72 shrink-0 border-l bg-card lg:block">
      {@render conversations()}
    </aside>
  {/if}
</div>

{#if history}
  <Dialog title={t('Your conversations')} drawer onclose={() => (history = false)}>
    <div class="-mx-5 -mb-5 h-[calc(100dvh-5.25rem)]">{@render conversations()}</div>
  </Dialog>
{/if}
{#if sent && current}
  <Dialog title={t('What was sent')} drawer onclose={() => (sent = undefined)}>
    <div class="space-y-4">
      <p class="text-muted-foreground">
        {t('{provider} received this, and the earlier messages of this conversation. Sensitive data was replaced first. Names of colleagues and of other applications were replaced too, also where this does not show it.', { provider: sent.provider })}
      </p>
      <p class="rounded-control border bg-background p-3 font-mono text-xs/5 wrap-anywhere">
        {sent.sent}
      </p>
      <AdvisorFacts facts={sent.facts} names={current.names} />
    </div>
  </Dialog>
{/if}
{#if event}
  <EventDetail id={event} onclose={() => (event = '')} />
{/if}
{#if deleting}
  <Confirm
    title={t('Delete this conversation?')}
    action={t('Delete')}
    onclose={() => (deleting = undefined)}
    onconfirm={remove}
  >
    <p>{t('It is deleted from this server. {company} may keep what it received.', { company })}</p>
  </Confirm>
{/if}

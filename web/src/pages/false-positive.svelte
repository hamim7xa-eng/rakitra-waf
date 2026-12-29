<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W16 -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import { api, ask, message } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import MistakeCard from '$lib/components/mistake-card.svelte';
  import Steps from '$lib/components/steps.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Title from '$lib/components/ui/title.svelte';

  import { Resource } from '$lib/resource.svelte';
  import { RuleTitles } from '$lib/rule-titles.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

  const steps: [string, string][] = [
    [t('Look at what was sent'), t('Would a normal visitor write this?')],
    [t('A real visitor? Let it through'), t('Only that value on that page is no longer checked.')],
    [t('An attack? Say so'), t('It stays blocked, and leaves this list.')],
  ];
  const PART = 10;

  const titles = new RuleTitles();
  const groups = new Resource(() => ask(api.GET('/api/v1/false-positives')));
  let open = $state('');
  let error = $state('');
  let done = $state('');
  /** The example of the group that was just called an attack. */
  let undo = $state('');
  let busy = $state(false);
  let app = $state('');
  let limit = $state(PART);
  const apps = $derived([...new Set(groups.data?.map((group) => group.app))].sort());
  // The chosen application may have nothing left.
  const found = $derived(
    groups.data?.filter((group) => !apps.includes(app) || group.app === app) ?? [],
  );

  async function judge(id: string, verdict: 'attack' | 'mistake') {
    error = done = undo = '';
    busy = true;
    try {
      const params = { path: { id } };
      await ask(api.POST('/api/v1/events/{id}/judge', { params, body: { verdict } }));
      if (verdict === 'attack') {
        done = t('Marked as an attack. It stays blocked, and you will not be asked again.');
        undo = id;
      }
      await groups.refresh();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  function finish(text: string) {
    done = text;
    undo = '';
    void groups.refresh();
  }
</script>

<Title
  text={t('Blocked by mistake?')}
  about={t('Sometimes an ordinary visitor writes something that looks like an attack. This is called a false positive. These requests from the last 7 days could be that, and only you can tell.')}
/>
<Steps {steps} />
{#if done}
  <Notice kind="success" class="mb-4">
    {done}
    {#if undo}
      <button type="button" class="link" disabled={busy} onclick={() => judge(undo, 'mistake')}>
        {t('Undo')}
      </button>
    {/if}
  </Notice>
{/if}
{#if error}<Notice kind="danger" class="mb-4">{error}</Notice>{/if}
<Load resource={groups}>
  {#snippet children(list)}
    {#if list.length === 0}
      <Card class="flex flex-col items-center gap-2 py-12 text-center">
        <CircleCheck class="size-10 text-success" />
        <h2 class="text-section-title font-semibold">{t('Nothing to check')}</h2>
        <p class="max-w-md text-muted-foreground">
          {t('No blocked request looks like a mistake. If a visitor says they were blocked, ask for the ID on their block page and search for it under Events.')}
        </p>
      </Card>
    {:else}
      <div class="mb-4 flex flex-wrap items-center gap-3">
        <p class="mr-auto text-muted-foreground">
          <Say text={n(found.length, '<strong>1</strong> question waiting. Nothing changes until you answer.', '<strong>{count}</strong> questions waiting. Nothing changes until you answer.')}>
            {#snippet strong(text: string)}<strong class="text-foreground">{text}</strong>{/snippet}
          </Say>
        </p>
        {#if apps.length > 1}
          <Choice
            label={t('Application')}
            options={[
              { value: '', label: t('All') },
              ...apps.map((name) => ({ value: name, label: name })),
            ]}
            bind:value={app}
          />
        {/if}
      </div>
      {#if !session.can('events:write')}
        <Notice kind="warning" class="mb-4">{t('Only an Operator or Admin can answer.')}</Notice>
      {/if}
      <ul class="space-y-4">
        {#each found.slice(0, limit) as group (`${group.app} ${group.method} ${group.path} ${group.rule} ${group.location}`)}
          <li>
            <MistakeCard
              {group}
              {titles}
              {busy}
              onopen={() => (open = group.example)}
              onattack={() => judge(group.example, 'attack')}
              ondone={finish}
            />
          </li>
        {/each}
      </ul>
      {#if found.length > limit}
        <Button variant="outline" class="mt-4" onclick={() => (limit += PART)}>{t('Show more')}</Button>
      {/if}
    {/if}
  {/snippet}
</Load>
{#if open}
  <EventDetail id={open} {titles} onclose={() => (open = '')} onchange={groups.refresh} />
{/if}

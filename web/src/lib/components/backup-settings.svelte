<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import CalendarClock from '@lucide/svelte/icons/calendar-clock';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import NewSecret from '$lib/components/new-secret.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Count from '$lib/components/ui/count.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import { n, t } from '$lib/i18n';

  type Props = { found: Schemas['Backups']; refresh: () => Promise<void> };
  let { found, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => found);
  let schedule = $state(start.passphrase_set ? start.schedule : 'daily');
  let keep = $state(start.keep);
  let changing = $state(false);
  let passphrase = $state('');
  let ok = $state(false);
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');
  const asked = $derived(changing || !found.passphrase_set);

  const send: Send = (step) => {
    const body = { schedule, keep: Number(keep), passphrase: (asked && passphrase) || null, ...step };
    return ask(api.POST('/api/v1/backups/settings', { body }));
  };

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    }
  }

  async function saved(text: string) {
    done = text;
    passphrase = '';
    changing = false;
    await refresh();
  }
</script>

<form onsubmit={save} class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <Section
    icon={KeyRound}
    title={t('Passphrase')}
    about={t('It locks every backup, because a backup contains passwords and keys. Without it nobody can open a backup, not even you. Keep it somewhere outside this server.')}
  >
    {#snippet action()}
      {#if found.passphrase_set && !changing}
        <Button variant="outline" onclick={() => (changing = true)}>{t('Change passphrase')}</Button>
      {/if}
    {/snippet}
    {#if asked}
      <NewSecret
        kind="passphrase"
        hint={found.passphrase_set
          ? t('Backups that exist still open with the old passphrase only.')
          : t('A few random words are strong and easy to write down.')}
        bind:value={passphrase}
        bind:ok
      />
      {#if changing}
        <Button
          variant="ghost"
          onclick={() => {
            changing = false;
            passphrase = '';
          }}>{t('Keep the current passphrase')}</Button
        >
      {/if}
    {:else}
      <p class="font-semibold text-success">{t('✓ A passphrase is set')}</p>
    {/if}
  </Section>
  <Section
    icon={CalendarClock}
    title={t('Automatic backups')}
    about={t('Made by the server itself. The oldest automatic ones make room for new ones. Backups you make yourself stay.')}
  >
    <div>
      <p class="mb-2 font-semibold" aria-hidden="true">{t('How often')}</p>
      <div class="w-fit">
        <Choice
          label={t('How often')}
          options={[
            { value: 'daily', label: t('Every day') },
            { value: 'weekly', label: t('Every week') },
            { value: 'off', label: t('Never') },
          ]}
          bind:value={schedule}
        />
      </div>
    </div>
    {#if schedule !== 'off'}
      <Count
        label={t('How many to keep')}
        unit={n(keep, 'backup', 'backups')}
        max={1000}
        hint={keep > 1
          ? schedule === 'daily'
            ? n(keep, 'You can go back about 1 day.', 'You can go back about {count} days.')
            : n(keep, 'You can go back about 1 week.', 'You can go back about {count} weeks.')
          : undefined}
        bind:value={keep}
      />
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end">
      <Button type="submit" disabled={asked && !ok}>{t('Review and save')}</Button>
    </div>
  </Section>
</form>

{#if plan}
  <Review title={t('Backup settings')} {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

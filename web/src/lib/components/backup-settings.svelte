<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';

  type Props = { found: Schemas['Backups']; refresh: () => Promise<void> };
  let { found, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => found);
  let schedule = $state(start.schedule);
  let keep = $state(start.keep);
  let passphrase = $state('');
  let again = $state('');
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');

  const send: Send = (step) => {
    const body = { schedule, keep: Number(keep), passphrase: passphrase || null, ...step };
    return ask(api.POST('/api/v1/backups/settings', { body }));
  };

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    if (passphrase !== again) {
      error = 'The two passphrases do not match.';
      return;
    }
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    }
  }

  async function saved(text: string) {
    done = text;
    passphrase = again = '';
    await refresh();
  }
</script>

<Card>
  <form onsubmit={save} class="space-y-4">
    <h2 class="text-section-title font-semibold">Schedule and passphrase</h2>
    {#if done}<Notice kind="success">{done}</Notice>{/if}
    <div class="grid gap-4 sm:grid-cols-2">
      <Field label="Schedule">
        {#snippet control(id)}
          <select {id} class="field" bind:value={schedule}>
            <option value="off">Off</option>
            <option value="daily">Daily</option>
            <option value="weekly">Weekly</option>
          </select>
        {/snippet}
      </Field>
      <Field
        label="Automatic backups to keep"
        hint="Backups made by hand are not deleted."
        type="number"
        min="1"
        max="1000"
        required
        bind:value={keep}
      />
      <Field
        label={found.passphrase_set ? 'New passphrase' : 'Passphrase'}
        hint={found.passphrase_set
          ? 'Empty: unchanged. Old backups keep using the old passphrase.'
          : 'At least 12 characters. Backups cannot be opened without it, so keep a copy elsewhere.'}
        type="password"
        autocomplete="new-password"
        minlength={12}
        bind:value={passphrase}
      />
      <Field
        label="Repeat passphrase"
        type="password"
        autocomplete="new-password"
        bind:value={again}
      />
    </div>
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end"><Button type="submit">Save</Button></div>
  </form>
</Card>

{#if plan}
  <Review title="Backup schedule" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

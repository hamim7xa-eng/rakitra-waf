<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Changes the mode of an application (W06). -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { modeNames, type Mode } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatTime } from '$lib/format';
  import { session } from '$lib/session.svelte';

  type Props = { app: Schemas['App']; ondone: (text: string) => void | Promise<void> };
  let { app, ondone }: Props = $props();
  const about: Record<Mode, string> = {
    block: 'Attacks are blocked.',
    detect: 'Attacks are recorded but still passed to the application.',
    off: 'Requests are not inspected. Use this only temporarily.',
  };
  const modes: Mode[] = ['block', 'detect', 'off'];
  // The page shows this component again after a change.
  // svelte-ignore state_referenced_locally
  let mode = $state(app.mode as Mode);
  let reason = $state('');
  let hours = $state(1);
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');
  const allowed = $derived(session.can('apps:mode'));

  const send: Send = (step) => {
    const body = { mode, reason, hours: mode === 'off' ? hours : null, ...step };
    const params = { path: { name: app.name } };
    return ask(api.POST('/api/v1/apps/{name}/mode', { params, body }));
  };

  async function preview(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Card>
  <form onsubmit={preview} class="space-y-4">
    <fieldset disabled={!allowed}>
      <legend class="mb-3 text-section-title font-semibold">Mode</legend>
      <div class="grid gap-3 md:grid-cols-3">
        {#each modes as option (option)}
          <label class="flex gap-2 rounded-control border p-3 has-checked:border-brand">
            <input type="radio" name="mode" value={option} bind:group={mode} class="mt-1 self-start" />
            <span>
              <strong>{modeNames[option]}</strong><br />
              <span class="text-muted-foreground">{about[option]}</span>
            </span>
          </label>
        {/each}
      </div>
    </fieldset>
    {#if app.paused_until}
      <Notice kind="warning">
        Protection is off and turns itself back on at {formatTime(app.paused_until)}.
      </Notice>
    {/if}
    {#if !allowed}
      <p class="text-muted-foreground">Changing the mode requires the Operator role.</p>
    {:else if mode !== app.mode}
      <div class="grid gap-4 md:grid-cols-2">
        <Field
          label="Reason"
          hint={mode === 'off' ? undefined : 'Optional. Shown in the history.'}
          required={mode === 'off'}
          bind:value={reason}
        />
        {#if mode === 'off'}
          <Field label="Turn back on after">
            {#snippet control(id)}
              <select {id} class="field" bind:value={hours}>
                <option value={1}>1 hour</option>
                <option value={4}>4 hours</option>
                <option value={24}>1 day</option>
                <option value={168}>7 days</option>
              </select>
            {/snippet}
          </Field>
        {/if}
      </div>
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <Button type="submit" disabled={busy}>Review changes</Button>
    {/if}
  </form>
</Card>

{#if plan}
  <Review
    title="Change the mode of {app.name}"
    {plan}
    {send}
    onclose={() => (plan = undefined)}
    {ondone}
  />
{/if}

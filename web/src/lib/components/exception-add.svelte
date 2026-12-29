<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W17: lets one value through, after showing what that does. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { placeText } from '$lib/events';
  import { formatNumber, formatTime } from '$lib/format';
  import type { RuleTitles } from '$lib/rule-titles.svelte';

  type Props = {
    event: Schemas['Event'];
    titles: RuleTitles;
    /** 7, 30 or 90. */
    start?: string;
    onclose: () => void;
    ondone: (text: string) => void;
  };
  let { event, titles, start = '30', onclose, ondone }: Props = $props();

  const places = $derived([...new Set(event.rules.map((hit) => hit.location))]);
  // svelte-ignore state_referenced_locally
  let place = $state(places[0] ?? '');
  // svelte-ignore state_referenced_locally
  let days = $state(start);
  let reason = $state('');
  let plan = $state.raw<Schemas['ExceptionPlan']>();
  let error = $state('');
  let busy = $state(false);
  const rules = $derived([
    ...new Set(event.rules.filter((hit) => hit.location === place).map((hit) => hit.rule)),
  ]);

  async function submit(submitted: SubmitEvent) {
    submitted.preventDefault();
    busy = true;
    error = '';
    try {
      const several = places.length > 1;
      const body = {
        event: event.id,
        expires_hours: Number(days) * 24,
        reason,
        dry_run: !plan,
        // The rest is taken from the event.
        app: null,
        path: null,
        methods: null,
        rules: several ? $state.snapshot(rules) : [],
        location: several ? place : null,
        whole_request: false,
      };
      const answer = await ask(api.POST('/api/v1/exceptions', { body }));
      if (!plan) {
        plan = answer;
        return;
      }
      ondone(`This gets through until ${formatTime(answer.exception.expires)}.`);
      onclose();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

{#snippet scope(app: string, methods: string[], path: string, location: string | null, ids: string[])}
  <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 rounded-card border bg-background p-4">
    <dt class="text-muted-foreground">No longer checks</dt>
    <dd class="font-semibold">{location ? placeText(location) : 'the whole request'}</dd>
    <dt class="text-muted-foreground">For</dt>
    <dd>{titles.all(ids)}</dd>
    <dt class="text-muted-foreground">Only on</dt>
    <dd class="wrap-anywhere">
      <span class="font-mono text-xs/4">{methods.join(', ')} {path}</span> of {app}
    </dd>
  </dl>
{/snippet}

<Dialog title="Let this through" {onclose}>
  <form onsubmit={submit} class="space-y-5">
    {#if plan}
      {const { exception, impact, warnings } = $derived(plan)}
      {@render scope(
        exception.app,
        exception.methods,
        exception.path,
        exception.location ?? null,
        exception.rules,
      )}
      <div>
        <h3 class="font-semibold">What will change</h3>
        <ul class="mt-2 list-disc space-y-1 pl-5">
          <li>
            {#if impact.newly_allowed}
              <strong>{formatNumber(impact.newly_allowed)}</strong> of the
              {formatNumber(impact.examined)} requests recorded in the last 7 days would now get through.
            {:else}
              None of the {formatNumber(impact.examined)} recorded requests would change. It only helps
              requests from now on.
            {/if}
          </li>
          <li>
            {impact.allowed_attacks
              ? `${formatNumber(impact.allowed_attacks)} of them were marked as attacks.`
              : 'None of them were marked as an attack.'}
          </li>
          <li>Attacks in other values and on other pages are still blocked.</li>
        </ul>
      </div>
      {#each warnings as warning (warning)}<Notice kind="warning">{warning}.</Notice>{/each}
    {:else}
      <p class="text-muted-foreground">
        This makes an exception, as small as possible. Everything else about the request is still
        checked.
      </p>
      {#if places.length > 1}
        <Field label="Which value is safe?" hint="Several values were stopped. Make one exception for each.">
          {#snippet control(id)}
            <select {id} class="field" bind:value={place}>
              {#each places as item (item)}<option value={item}>{placeText(item)}</option>{/each}
            </select>
          {/snippet}
        </Field>
      {/if}
      {@render scope(event.app, [event.method], event.path, place, rules)}
      <Field
        label="Why is this safe?"
        hint="Your team sees this later, for example: customers may use HTML in comments."
        required
        bind:value={reason}
      />
      <div class="space-y-1">
        <p class="font-semibold">For how long?</p>
        <div class="flex">
          <Choice
            label="For how long?"
            options={['7', '30', '90'].map((value) => ({ value, label: `${value} days` }))}
            bind:value={days}
          />
        </div>
        <p class="text-muted-foreground">Then it is checked again. You can give it more time later.</p>
      </div>
    {/if}
    {#if error}<Notice kind="danger">{error}</Notice>{/if}
    <div class="flex justify-end gap-2">
      <Button variant="outline" onclick={() => (plan ? (plan = undefined) : onclose())}>
        {plan ? 'Back' : 'Cancel'}
      </Button>
      <Button type="submit" disabled={busy}>
        {plan ? 'Let it through' : busy ? 'Checking…' : 'See the effect'}
      </Button>
    </div>
  </form>
</Dialog>

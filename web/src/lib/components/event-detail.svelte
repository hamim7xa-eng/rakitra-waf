<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W15, and the form of W17 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import AccessAdd from '$lib/components/access-add.svelte';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatExact, formatNumber, formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';

  type Props = { id: string; onclose: () => void; onchange?: () => void };
  let { id, onclose, onchange }: Props = $props();
  // svelte-ignore state_referenced_locally
  const params = { path: { id } };
  const detail = new Resource(() => ask(api.GET('/api/v1/events/{id}', { params })));

  let excepting = $state(false);
  let refusing = $state(false);
  let days = $state(7);
  let reason = $state('');
  let plan = $state.raw<Schemas['ExceptionPlan']>();
  let error = $state('');
  let done = $state('');
  let busy = $state(false);

  async function attempt(work: () => Promise<void>) {
    busy = true;
    error = done = '';
    try {
      await work();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  const judge = (verdict: 'attack' | 'mistake') =>
    attempt(async () => {
      const answer = await ask(
        api.POST('/api/v1/events/{id}/judge', { params, body: { verdict } }),
      );
      done = answer.message;
      onchange?.();
    });

  const except = (event: SubmitEvent) => {
    event.preventDefault();
    return attempt(async () => {
      const body = {
        event: id,
        expires_hours: days * 24,
        reason,
        dry_run: !plan,
        // Taken from the event.
        app: null,
        path: null,
        methods: null,
        rules: [],
        location: null,
        whole_request: false,
      };
      const answer = await ask(api.POST('/api/v1/exceptions', { body }));
      if (!plan) {
        plan = answer;
        return;
      }
      done = `Exception ${answer.exception.id} is active until ${formatTime(answer.exception.expires)}.`;
      excepting = false;
      plan = undefined;
      onchange?.();
    });
  };
</script>

<Dialog title={id.toUpperCase()} {onclose} drawer>
  <Load resource={detail}>
    {#snippet children({ event, reasons, request })}
      <div class="space-y-5">
        <p class="flex flex-wrap items-center gap-2">
          <Badge name={badge(event.action)} />
          {formatExact(event.time)}, {event.app}, score {event.score} of threshold {event.threshold}
        </p>
        {#if event.error}<Notice kind="warning">Inspection failed: {event.error}</Notice>{/if}
        {#each reasons as item, index (index)}
          <section class="rounded-card border p-4">
            <h3 class="font-semibold">{item.text}</h3>
            {#if item.matched}
              <p class="mt-2 font-mono text-xs/4 break-all whitespace-pre-wrap">
                {item.before}<mark class="bg-primary text-primary-foreground">{item.matched}</mark
                >{item.after}
              </p>
            {/if}
            <p class="mt-2 text-muted-foreground">
              Rule <span class="font-mono text-xs/4">{item.rule}</span>
              {item.name ? `(${item.name})` : ''} in {item.location}
            </p>
          </section>
        {/each}
        <section>
          <h3 class="font-semibold">Client</h3>
          <p class="mt-1">
            <span class="font-mono text-xs/4">{event.client ?? 'unknown'}</span>
            {event.country ?? ''}
            {event.asn ? `AS${event.asn}` : ''}
          </p>
          {#if event.client && session.can('access:write')}
            <Button variant="outline" class="mt-2" onclick={() => (refusing = true)}>Block IP</Button>
          {/if}
          {#if refusing && event.client}
            <AccessAdd
              kind="ip"
              apps={[event.app]}
              start={{ app: event.app, values: [event.client], reason: `Event ${event.id}` }}
              onclose={() => (refusing = false)}
              ondone={(text) => (done = text)}
            />
          {/if}
        </section>
        <section>
          <h3 class="font-semibold">Request</h3>
          {#if request}
            <p class="mt-1 text-muted-foreground">Passwords, tokens, and cookies are masked.</p>
            <pre
              class="mt-2 rounded-control border bg-background p-3 font-mono text-xs/4 break-all whitespace-pre-wrap">{request.method} {request.target}
{request.headers.map(([name, value]) => `${name}: ${value}`).join('\n')}{request.body ? `\n\n${request.body}` : ''}</pre>
          {:else}
            <p class="mt-1 text-muted-foreground">Not recorded, or already deleted.</p>
          {/if}
        </section>
        {#if done}<Notice kind="success">{done}</Notice>{/if}
        {#if error}<Notice kind="danger">{error}</Notice>{/if}
        {#if excepting}
          <form onsubmit={except} class="space-y-4 rounded-card border p-4">
            <h3 class="font-semibold">Create an exception</h3>
            {#if !plan}
              <p>Covers only the value, path, and rule from this event. Everything else is still inspected.</p>
              <Field label="Expires after">
                {#snippet control(id)}
                  <select {id} class="field" bind:value={days}>
                    {#each [7, 30, 90] as option (option)}
                      <option value={option}>{option} days</option>
                    {/each}
                  </select>
                {/snippet}
              </Field>
              <Field label="Reason" required bind:value={reason} />
            {:else}
              <dl class="space-y-1">
                <div>
                  <dt class="inline font-semibold">Scope:</dt>
                  <dd class="inline">
                    {plan.exception.app}
                    {plan.exception.methods.join(', ')}
                    <span class="font-mono text-xs/4">{plan.exception.path}</span>,
                    {plan.exception.location ?? 'the whole request'}, rule
                    <span class="font-mono text-xs/4">{plan.exception.rules.join(', ')}</span>
                  </dd>
                </div>
                <div>
                  <dt class="inline font-semibold">Impact:</dt>
                  <dd class="inline">
                    {formatNumber(plan.impact.newly_allowed)} of
                    {formatNumber(plan.impact.examined)} recorded requests would get through,
                    {formatNumber(plan.impact.allowed_attacks)} of them marked as attacks.
                  </dd>
                </div>
              </dl>
              {#each plan.warnings as warning (warning)}<Notice kind="warning">{warning}</Notice>{/each}
            {/if}
            <div class="flex justify-end gap-2">
              <Button
                variant="outline"
                onclick={() => (plan ? (plan = undefined) : (excepting = false))}
              >
                {plan ? 'Edit' : 'Cancel'}
              </Button>
              <Button type="submit" disabled={busy}>{plan ? 'Apply' : 'Preview impact'}</Button>
            </div>
          </form>
        {:else if event.rules.length > 0}
          <div class="flex flex-wrap gap-2">
            <Button
              variant="outline"
              disabled={busy || !session.can('events:write')}
              onclick={() => judge('mistake')}>This is a false positive</Button
            >
            <Button
              variant="outline"
              disabled={busy || !session.can('events:write')}
              onclick={() => judge('attack')}>This is an attack</Button
            >
            <Button
              variant="outline"
              disabled={!session.can('exceptions:write')}
              onclick={() => (excepting = true)}>Create exception</Button
            >
          </div>
          {#if !session.can('events:write')}
            <p class="text-muted-foreground">Requires the Operator role.</p>
          {/if}
        {/if}
      </div>
    {/snippet}
  </Load>
</Dialog>

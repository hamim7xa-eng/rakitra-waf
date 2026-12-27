<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber } from '$lib/format';

  type Props = { overview: Schemas['DataOverview']; refresh: () => Promise<void> };
  let { overview, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  const start = untrack(() => overview.settings);
  let eventDays = $state(start.event_days);
  let recording = $state(start.recording);
  let recordingDays = $state(start.recording_days);
  let sample = $state(start.sample_percent);
  let auditDays = $state(start.audit_days);
  let maxMb = $state(start.max_mb);
  let mask = $state([...start.mask]);
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');

  const used = $derived(Math.ceil(overview.bytes / 1024 / 1024));

  const send: Send = (step) => {
    const settings = {
      event_days: Number(eventDays),
      recording,
      recording_days: Number(recordingDays),
      sample_percent: Number(sample),
      audit_days: Number(auditDays),
      max_mb: Number(maxMb),
      mask,
    };
    return ask(api.POST('/api/v1/data', { body: { settings, ...step } }));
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
    await refresh();
  }
</script>

<form onsubmit={save} class="space-y-6">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Retention</h2>
    <p>
      Currently stored: {formatNumber(overview.events)} events, {formatNumber(overview.recordings)}
      recordings, {formatNumber(overview.audit_entries)} audit entries.
    </p>
    <div class="grid gap-4 sm:grid-cols-3">
      <Field label="Events (days)" type="number" min="1" required bind:value={eventDays} />
      <Field label="Replay recordings (days)" type="number" min="1" required bind:value={recordingDays} />
      <Field label="Audit log (days)" type="number" min="30" required bind:value={auditDays} />
    </div>
  </Card>
  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Recordings and disk</h2>
    <Check
      label="Record requests for replay"
      hint="Requests that match a rule are always recorded. Only a sample of the others is."
      bind:checked={recording}
    />
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Sampling of normal requests (%)"
        type="number"
        min="0"
        max="100"
        required
        bind:value={sample}
      />
      <Field
        label="Disk limit (MB)"
        hint="The oldest data is deleted when the database grows larger."
        type="number"
        min="10"
        required
        bind:value={maxMb}
      />
    </div>
    <div>
      <p id="used">Used: {formatNumber(used)} MB of {formatNumber(overview.settings.max_mb)} MB</p>
      <div
        role="meter"
        aria-labelledby="used"
        aria-valuemin="0"
        aria-valuemax={overview.settings.max_mb}
        aria-valuenow={used}
        class="mt-1 h-2 overflow-hidden rounded-control border"
      >
        <div
          class="h-full bg-primary"
          style:width="{Math.min(100, (used / overview.settings.max_mb) * 100)}%"
        ></div>
      </div>
    </div>
  </Card>
  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Privacy</h2>
    <p>Passwords, tokens, cookies, and authorization headers are always masked before they are stored.</p>
    <Lines
      label="Also mask"
      hint="Parameter or field names, one per line."
      bind:value={mask}
    />
    <p class="text-muted-foreground">Telemetry: none. Rakitra WAF sends no data to its makers.</p>
  </Card>
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  <div class="flex justify-end"><Button type="submit">Save</Button></div>
</form>

{#if plan}
  <Review title="Data and privacy" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

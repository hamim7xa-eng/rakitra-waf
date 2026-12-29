<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import CalendarClock from '@lucide/svelte/icons/calendar-clock';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import Replay from '@lucide/svelte/icons/rotate-ccw';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Count from '$lib/components/ui/count.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import Tags from '$lib/components/ui/tags.svelte';
  import { formatNumber } from '$lib/format';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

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
  const limit = $derived(overview.settings.max_mb);
  const share = $derived(Math.min(100, (used / limit) * 100));
  const size = (mb: number) =>
    mb >= 1024 ? `${formatNumber(Math.round((mb / 1024) * 10) / 10)} GB` : `${formatNumber(mb)} MB`;
  const always = [t('Passwords'), t('Tokens'), t('Cookies'), t('Sign-in headers')];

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

<form onsubmit={save} class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  <Section
    icon={CalendarClock}
    title={t('How long to keep things')}
    about={t('Older data is deleted by itself. Keeping less is better for privacy, keeping more helps to look back.')}
  >
    <div class="grid gap-6 lg:grid-cols-3">
      <Count
        label={t('Events')}
        unit={t('days')}
        hint={t('What was blocked or found suspicious. {events} now.', { events: formatNumber(overview.events) })}
        bind:value={eventDays}
      />
      <Count
        label={t('Recorded requests')}
        unit={t('days')}
        hint={t('Used to try out a change. {recordings} now.', { recordings: formatNumber(overview.recordings) })}
        bind:value={recordingDays}
      />
      <Count
        label={t('Audit log')}
        unit={t('days')}
        min={30}
        hint={t('Who did what. At least 30 days. {audit_entries} now.', { audit_entries: formatNumber(overview.audit_entries) })}
        bind:value={auditDays}
      />
    </div>
  </Section>
  <Section
    icon={Replay}
    title={t('Record requests')}
    about={t('With recorded requests you can see what a new rule would have done, before you turn it on.')}
  >
    {#snippet action()}<Switch label={t('Record requests')} bare bind:checked={recording} />{/snippet}
    {#if recording}
      <Count
        label={t('Share of normal requests to record')}
        unit="%"
        min={0}
        max={100}
        hint={Number(sample) === 0
            ? t('Requests that match a rule are always recorded. Of the others, none are.')
            : Number(sample) === 100
              ? t('Requests that match a rule are always recorded. Of the others, all are.')
              : t('Requests that match a rule are always recorded. Of the others, about {count} of every 100 are.', { count: sample })}
        bind:value={sample}
      />
    {:else}
      <p class="text-muted-foreground">
        {t('“Try a change” and “Ready to block?” cannot tell you much without recorded requests.')}
      </p>
    {/if}
  </Section>
  <Section
    icon={HardDrive}
    title={t('Disk space')}
    about={t('When the limit is reached, the oldest data is deleted first, even if it is not that old yet.')}
  >
    <div>
      <p id="used" class="mb-2">
        <Say text={t('<big>{used}</big> of {limit} used')} values={{ used: size(used), limit: size(limit) }}>
          {#snippet big(text: string)}<strong class="text-section-title">{text}</strong>{/snippet}
        </Say>
      </p>
      <div
        role="meter"
        aria-labelledby="used"
        aria-valuemin="0"
        aria-valuemax={limit}
        aria-valuenow={used}
        class="h-2.5 overflow-hidden rounded-full bg-border"
      >
        <div class={['h-full rounded-full', share > 90 ? 'bg-danger' : 'bg-brand']} style:width="{share}%"></div>
      </div>
      {#if share > 90}
        <p class="mt-2 text-warning">{t('⚠ Almost full. The oldest data is deleted soon.')}</p>
      {/if}
    </div>
    <Count
      label={t('Limit')}
      unit={t('MB')}
      min={10}
      hint={Number(maxMb) >= 1024 ? t('That is {maxMb}.', { maxMb: size(Number(maxMb)) }) : undefined}
      bind:value={maxMb}
    />
  </Section>
  <Section
    icon={EyeOff}
    title={t('Hide personal data')}
    about={t('These values are replaced before anything is stored, so nobody can read them later.')}
  >
    <div>
      <p class="mb-2 font-semibold">{t('Always hidden')}</p>
      <ul class="flex flex-wrap gap-1.5">
        {#each always as text (text)}
          <li class="rounded-md bg-border/60 px-2 text-xs/7">
            <span class="text-success" aria-hidden="true">✓</span>
            {text}
          </li>
        {/each}
      </ul>
    </div>
    <Tags
      label={t('Hide these fields too')}
      hint={t('The names of fields in your forms or addresses, for example national_id. Press Enter after each.')}
      placeholder="national_id"
      bind:value={mask}
    />
  </Section>
  {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
  <div class="flex justify-end"><Button type="submit">{t('Review and save')}</Button></div>
</form>

{#if plan}
  <Review title={t('Data and privacy')} {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}

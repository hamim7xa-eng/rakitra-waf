<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Changes the mode of an application (W06). -->
<script lang="ts">
  import Eye from '@lucide/svelte/icons/eye';
  import Octagon from '@lucide/svelte/icons/octagon';
  import Shield from '@lucide/svelte/icons/shield';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { modeNames, type Mode } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import { formatTime } from '$lib/format';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';

  type Props = { app: Schemas['App']; ondone: (text: string) => void | Promise<void> };
  let { app, ondone }: Props = $props();
  const about: Record<Mode, string> = {
    block: t('Attacks are stopped before they reach your application.'),
    detect: t('Attacks are only recorded. They still reach your application.'),
    off: t('Nothing is inspected. Only for a short time, to find a problem.'),
  };
  const icons = { block: Shield, detect: Eye, off: Octagon };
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

<Section
  icon={Shield}
  title={t('Protection mode')}
  about={t('What happens when a request looks like an attack. A change takes effect right away.')}
>
  <form onsubmit={preview} class="space-y-4">
    <fieldset disabled={!allowed}>
      <legend class="sr-only">{t('Mode')}</legend>
      <div class="grid gap-3 md:grid-cols-3">
        {#each modes as option (option)}
          <Option
            icon={icons[option]}
            name="mode"
            title={modeNames[option]}
            text={about[option]}
            checked={mode === option}
            onselect={() => (mode = option)}
          />
        {/each}
      </div>
    </fieldset>
    {#if app.paused_until}
      <Notice kind="warning">
        {t('Protection is off and turns itself back on at {paused_until}.', { paused_until: formatTime(app.paused_until) })}
      </Notice>
    {/if}
    {#if !allowed}
      <p class="text-muted-foreground">{t('Changing the mode requires the Operator role.')}</p>
    {:else if mode !== app.mode}
      <div class="grid gap-4 md:grid-cols-2">
        <Field
          label={t('Reason')}
          hint={mode === 'off' ? undefined : t('Optional. Shown in the history.')}
          required={mode === 'off'}
          bind:value={reason}
        />
        {#if mode === 'off'}
          <Field label={t('Turn back on after')}>
            {#snippet control(id)}
              <select {id} class="field" bind:value={hours}>
                <option value={1}>{t('1 hour')}</option>
                <option value={4}>{t('4 hours')}</option>
                <option value={24}>{t('1 day')}</option>
                <option value={168}>{t('7 days')}</option>
              </select>
            {/snippet}
          </Field>
        {/if}
      </div>
      {#if error}<Notice kind="danger">{error}</Notice>{/if}
      <Button type="submit" disabled={busy}>{t('Review changes')}</Button>
    {/if}
  </form>
</Section>

{#if plan}
  <Review
    title={t('Change the mode of {name}', { name: app.name })}
    {plan}
    {send}
    onclose={() => (plan = undefined)}
    {ondone}
  />
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W17: lets one value through, after showing what that does. -->
<script lang="ts">
  import { api, ask, message, type Schemas, sentence } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { placeText } from '$lib/events';
  import { formatNumber, formatTime } from '$lib/format';
  import type { RuleTitles } from '$lib/rule-titles.svelte';
  import { t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';
  import { said } from '$lib/server-text';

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
      ondone(t('This gets through until {expires}.', { expires: formatTime(answer.exception.expires) }));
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
    <dt class="text-muted-foreground">{t('No longer checks')}</dt>
    <dd class="font-semibold">{location ? placeText(location) : t('the whole request')}</dd>
    <dt class="text-muted-foreground">{t('For')}</dt>
    <dd>{titles.all(ids)}</dd>
    <dt class="text-muted-foreground">{t('Only on')}</dt>
    <dd class="wrap-anywhere">
      <Say text={t('<code>{page}</code> of {app}')} values={{ page: `${methods.join(', ')} ${path}`, app }} />
    </dd>
  </dl>
{/snippet}

<Dialog title={t('Let this through')} {onclose}>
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
        <h3 class="font-semibold">{t('What will change')}</h3>
        <ul class="mt-2 list-disc space-y-1 pl-5">
          <li>
            {#if impact.newly_allowed}
              <Say
                text={t('<b>{count}</b> of the {all} requests recorded in the last 7 days would now get through.')}
                values={{ count: formatNumber(impact.newly_allowed), all: formatNumber(impact.examined) }}
              />
            {:else}
              {t('None of the {examined} recorded requests would change. It only helps requests from now on.', { examined: formatNumber(impact.examined) })}
            {/if}
          </li>
          <li>
            {impact.allowed_attacks
              ? t('{allowed_attacks} of them were marked as attacks.', { allowed_attacks: formatNumber(impact.allowed_attacks) })
              : t('None of them were marked as an attack.')}
          </li>
          <li>{t('Attacks in other values and on other pages are still blocked.')}</li>
        </ul>
      </div>
      {#each warnings as warning (warning)}<Notice kind="warning">{sentence(said(warning))}</Notice>{/each}
    {:else}
      <p class="text-muted-foreground">
        {t('This makes an exception, as small as possible. Everything else about the request is still checked.')}
      </p>
      {#if places.length > 1}
        <Field label={t('Which value is safe?')} hint={t('Several values were stopped. Make one exception for each.')}>
          {#snippet control(id)}
            <select {id} class="field" bind:value={place}>
              {#each places as item (item)}<option value={item}>{placeText(item)}</option>{/each}
            </select>
          {/snippet}
        </Field>
      {/if}
      {@render scope(event.app, [event.method], event.path, place, rules)}
      <Field
        label={t('Why is this safe?')}
        hint={t('Your team sees this later, for example: customers may use HTML in comments.')}
        required
        bind:value={reason}
      />
      <div class="space-y-1">
        <p class="font-semibold">{t('For how long?')}</p>
        <div class="flex">
          <Choice
            label={t('For how long?')}
            options={['7', '30', '90'].map((value) => ({ value, label: t('{value} days', { value }) }))}
            bind:value={days}
          />
        </div>
        <p class="text-muted-foreground">{t('Then it is checked again. You can give it more time later.')}</p>
      </div>
    {/if}
    {#if error}<Notice kind="danger">{error}</Notice>{/if}
    <div class="flex justify-end gap-2">
      <Button variant="outline" onclick={() => (plan ? (plan = undefined) : onclose())}>
        {plan ? t('Back') : t('Cancel')}
      </Button>
      <Button type="submit" disabled={busy}>
        {plan ? t('Let it through') : busy ? t('Checking…') : t('See the effect')}
      </Button>
    </div>
  </form>
</Dialog>

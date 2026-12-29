<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Refuses or allows clients (W22), after showing what that does. -->
<script lang="ts">
  import { countries, countryName, kinds, type Kind } from '$lib/access';
  import Ban from '@lucide/svelte/icons/ban';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import MapPin from '@lucide/svelte/icons/map-pin';
  import X from '@lucide/svelte/icons/x';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AccessImpact from '$lib/components/access-impact.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import { formatNumber } from '$lib/format';
  import { session } from '$lib/session.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    kind: Kind;
    apps: string[];
    /** From a file instead of typed. */
    csv?: boolean;
    /** What is filled in already. */
    start?: { app?: string; values?: string[]; reason?: string };
    onclose: () => void;
    ondone: (text: string) => void;
  };
  let { kind, apps, csv = false, start = {}, onclose, ondone }: Props = $props();
  // svelte-ignore state_referenced_locally
  let values = $state(start.values ?? []);
  // svelte-ignore state_referenced_locally
  let reason = $state(start.reason ?? '');
  // svelte-ignore state_referenced_locally
  let app = $state(start.app ?? (session.me?.apps.length ? (apps[0] ?? '') : ''));
  let list = $state('deny');
  let hours = $state('168');
  let file = $state.raw<File>();
  let search = $state('');
  let plan = $state.raw<Schemas['AccessPlan']>();
  let error = $state('');
  let busy = $state(false);
  const options = $derived<List[]>(
    kind === 'ip' ? ['deny', 'allow'] : kind === 'country' ? ['deny', 'only'] : ['deny'],
  );
  const about = {
    ip: {
      deny: [t('Block'), t('They cannot open anything.')],
      allow: [t('Always let in'), t('Even when another list blocks them. Rules still check what they send.')],
      only: ['', ''],
    },
    country: {
      deny: [t('Block these countries'), t('Everyone else gets in, also when their country is unknown.')],
      allow: ['', ''],
      only: [t('Let in only these countries'), t('Everyone else is blocked, also when their country is unknown.')],
    },
  } as const;
  type List = 'deny' | 'allow' | 'only';
  const icons = { deny: Ban, allow: CircleCheck, only: MapPin };
  const periods = [
    { value: '1', label: t('1 hour') },
    { value: '24', label: t('1 day') },
    { value: '168', label: t('7 days') },
    { value: '720', label: t('30 days') },
    { value: '', label: t('Never') },
  ];
  const toggle = (code: string) =>
    (values = values.includes(code) ? values.filter((value) => value !== code) : [...values, code]);
  // svelte-ignore state_referenced_locally
  const first = start.values ?? [];
  /** What was chosen before opening this is seen without scrolling. */
  const ordered = [
    ...countries.filter(({ code }) => first.includes(code)),
    ...countries.filter(({ code }) => !first.includes(code)),
  ];
  const found = $derived(
    ordered.filter(({ code, name }) =>
      `${name} ${code}`.toLowerCase().includes(search.trim().toLowerCase()),
    ),
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      const body = {
        app: app || null,
        kind,
        list,
        values: $state.snapshot(values),
        csv: file ? await file.text() : null,
        reason,
        expires_hours: hours ? Number(hours) : null,
        own_address: null,
        dry_run: !plan,
      };
      const answer = await ask(api.POST('/api/v1/access', { body }));
      if (!plan) {
        plan = answer;
        return;
      }
      ondone(t('Added to the list: {count}. It works right away.', { count: formatNumber(answer.entries.length) }));
      onclose();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={plan ? t('This is the effect') : csv ? t('Import IPs from a file') : kinds[kind].add} {onclose}>
  <form onsubmit={submit} class="space-y-5">
    {#if plan}
      <AccessImpact {plan} />
    {:else}
      {#if options.length > 1 && kind !== 'asn'}
        <fieldset class="space-y-2">
          <legend class="mb-1 font-semibold">{t('What should happen?')}</legend>
          {#each options as option (option)}
            <Option
              icon={icons[option]}
              name="list"
              title={about[kind][option][0]}
              text={about[kind][option][1]}
              checked={list === option}
              onselect={() => (list = option)}
            />
          {/each}
        </fieldset>
      {/if}
      {#if csv}
        <Field
          label={t('CSV file')}
          type="file"
          hint={t('First column: IP or range. Second column: a reason, which is optional.')}
          accept=".csv,.txt,text/csv,text/plain"
          required
          onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
            (file = event.currentTarget.files?.[0])}
        />
      {:else if kind === 'country'}
        <fieldset>
          <legend class="font-semibold">{t('Countries')}</legend>
          {#if values.length}
            <ul class="mt-2 flex flex-wrap gap-2" aria-label={t('Selected countries')}>
              {#each values as code (code)}
                <li>
                  <button
                    type="button"
                    class="inline-flex items-center gap-1 rounded-full border bg-background px-3 py-1 hover:border-muted-foreground"
                    aria-label={t('Remove {code}', { code: countryName(code) })}
                    onclick={() => toggle(code)}
                    >{countryName(code)} <X class="size-3.5" aria-hidden="true" /></button
                  >
                </li>
              {/each}
            </ul>
          {/if}
          <input
            type="search"
            class="field my-2"
            aria-label={t('Search countries')}
            placeholder={t('Search a country')}
            bind:value={search}
          />
          <div class="h-44 overflow-y-auto rounded-control border p-1">
            {#each found as { code, name } (code)}
              <label class="flex items-center gap-2 rounded-control px-2 py-1.5 hover:bg-background">
                <input type="checkbox" checked={values.includes(code)} onchange={() => toggle(code)} />
                {name} <span class="ml-auto font-mono text-xs/4 text-muted-foreground">{code}</span>
              </label>
            {:else}
              <p class="p-2 text-muted-foreground">{t('No country has this name.')}</p>
            {/each}
          </div>
        </fieldset>
      {:else}
        <Lines
          label={kind === 'ip' ? t('IP addresses or ranges') : t('ASN numbers')}
          hint={kind === 'ip'
            ? t('One per line. 203.0.113.0/24 is a range of 256 addresses.')
            : t('One per line. The detail of an event shows the number of a visitor.')}
          placeholder={kind === 'ip' ? '203.0.113.7' : 'AS64496'}
          required
          bind:value={values}
        />
      {/if}
      <Field label={t('For')}>
        {#snippet control(id)}
          <select {id} class="field" bind:value={app}>
            <!-- Someone with only some applications cannot decide for the others. -->
            {#if !session.me?.apps.length}<option value="">{t('All applications')}</option>{/if}
            {#each apps as name (name)}<option>{name}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field
        label={t('Reason')}
        hint={csv
          ? t('Used for rows that have no reason of their own.')
          : t('So that others know later why this is here.')}
        required={!csv}
        bind:value={reason}
      />
      <div>
        <p class="mb-1 font-semibold" aria-hidden="true">{t('Ends after')}</p>
        <div class="flex"><Choice label={t('Ends after')} options={periods} bind:value={hours} /></div>
      </div>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end gap-2">
      <Button variant="outline" onclick={() => (plan ? (plan = undefined) : onclose())}>
        {plan ? t('Back') : t('Cancel')}
      </Button>
      <Button type="submit" disabled={busy || (!csv && values.length === 0)}>
        {plan ? t('Use it now') : t('See the effect')}
      </Button>
    </div>
  </form>
</Dialog>

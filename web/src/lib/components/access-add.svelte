<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Refuses or allows clients (W22), after showing what that does. -->
<script lang="ts">
  import { countries, lists, valueText, type Kind } from '$lib/access';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import AccessImpact from '$lib/components/access-impact.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { formatNumber } from '$lib/format';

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
  let app = $state(start.app ?? '');
  let list = $state('deny');
  let hours = $state<number | null>(24 * 7);
  let file = $state.raw<File>();
  let search = $state('');
  let plan = $state.raw<Schemas['AccessPlan']>();
  let error = $state('');
  let busy = $state(false);
  const options = $derived(
    { ip: ['deny', 'allow'], country: ['deny', 'only'], asn: ['deny'] }[kind],
  );
  const periods: [number | null, string][] = [
    [1, '1 hour'],
    [24, '1 day'],
    [24 * 7, '7 days'],
    [24 * 30, '30 days'],
    [null, 'Permanent'],
  ];
  const found = $derived(
    countries.filter(({ code, name }) =>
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
        expires_hours: hours,
        own_address: null,
        dry_run: !plan,
      };
      const answer = await ask(api.POST('/api/v1/access', { body }));
      if (!plan) {
        plan = answer;
        return;
      }
      ondone(`Entries added: ${formatNumber(answer.entries.length)}.`);
      onclose();
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  title={csv ? 'Import CSV' : { ip: 'Add IP', country: 'Add country', asn: 'Add ASN' }[kind]}
  {onclose}
>
  <form onsubmit={submit} class="space-y-4">
    {#if plan}
      <AccessImpact {plan} />
    {:else}
      {#if options.length > 1}
        <fieldset>
          <legend class="font-semibold">Action</legend>
          <div class="mt-1 flex flex-wrap gap-4">
            {#each options as option (option)}
              <label class="flex items-center gap-2">
                <input type="radio" value={option} bind:group={list} />
                {lists[option]?.text}
              </label>
            {/each}
          </div>
          <p class="mt-1 text-muted-foreground">
            {#if list === 'allow'}
              Never refused, even if it is on the deny list. Rules still inspect the content.
            {:else if list === 'only'}
              All other countries are refused, including visitors whose country is unknown.
            {/if}
          </p>
        </fieldset>
      {/if}
      {#if csv}
        <Field
          label="File CSV"
          hint="First column: IP or CIDR. Second column: an optional reason."
        >
          {#snippet control(id)}
            <input
              {id}
              type="file"
              accept=".csv,.txt,text/csv,text/plain"
              required
              class="field py-2"
              onchange={(event) => (file = event.currentTarget.files?.[0])}
            />
          {/snippet}
        </Field>
      {:else if kind === 'country'}
        <fieldset>
          <legend class="font-semibold">Countries</legend>
          <input
            type="search"
            class="field my-2"
            aria-label="Search countries"
            placeholder="Search"
            bind:value={search}
          />
          <div class="h-48 space-y-1 overflow-y-auto rounded-control border p-2">
            {#each found as { code, name } (code)}
              <label class="flex items-center gap-2">
                <input type="checkbox" value={code} bind:group={values} />
                {name} <span class="font-mono text-xs/4">{code}</span>
              </label>
            {/each}
          </div>
          <p class="mt-1 text-muted-foreground" role="status">
            {values.length
              ? values.map((value) => valueText({ kind, value })).join(', ')
              : 'Nothing selected yet.'}
          </p>
        </fieldset>
      {:else}
        <Lines
          label={kind === 'ip' ? 'IP or CIDR' : 'ASN number'}
          placeholder={kind === 'ip' ? '203.0.113.0/24' : 'AS64496'}
          required
          bind:value={values}
        />
      {/if}
      <Field label="Application">
        {#snippet control(id)}
          <select {id} class="field" bind:value={app}>
            <option value="">All applications</option>
            {#each apps as name (name)}<option>{name}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field
        label="Reason"
        hint={csv ? 'Used for rows that have no reason of their own.' : undefined}
        required={!csv}
        bind:value={reason}
      />
      <Field label="Expires after">
        {#snippet control(id)}
          <select {id} class="field" bind:value={hours}>
            {#each periods as [value, label] (label)}<option {value}>{label}</option>{/each}
          </select>
        {/snippet}
      </Field>
    {/if}
    {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
    <div class="flex justify-end gap-2">
      <Button variant="outline" onclick={() => (plan ? (plan = undefined) : onclose())}>
        {plan ? 'Edit' : 'Cancel'}
      </Button>
      <Button type="submit" disabled={busy || (!csv && values.length === 0)}>
        {plan ? 'Apply' : 'Preview impact'}
      </Button>
    </div>
  </form>
</Dialog>

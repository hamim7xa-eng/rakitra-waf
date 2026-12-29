<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The conditions of W19 -->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import type { Schemas } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import {
    emptyRow,
    fieldNames,
    needsValue,
    operatorNames,
    toCondition,
    toRows,
    type Condition,
    type Operator,
    type Rows,
  } from '$lib/rules';
  import { t } from '$lib/i18n';

  type Props = {
    when: Condition | null;
    /** Which of them held in the last test. */
    results: Schemas['Comparison'][];
  };
  let { when = $bindable(), results = $bindable() }: Props = $props();
  // Kept apart, so that a row stays while its value is still incomplete.
  // svelte-ignore state_referenced_locally
  let rows = $state<Rows>(toRows(when) ?? { any: false, list: [] });
  const save = () => {
    when = toCondition($state.snapshot(rows));
    // They were about the condition before.
    results = [];
  };
  const holds = (index: number) => results.find((item) => item.place === `${index + 1}`)?.holds;
  const fits = (operator: string, field: string) =>
    !(field === 'ip' && /with|regex|contains|than/.test(operator));
</script>

<fieldset class="space-y-3" oninput={save} onchange={save}>
  <legend class="sr-only">{t('Conditions')}</legend>
  {#if rows.list.length > 1}
    <label class="flex items-center gap-2">
      {t('Match when')}
      <select class="field w-auto" bind:value={rows.any}>
        <option value={false}>{t('all of these are true')}</option>
        <option value={true}>{t('one of these is true')}</option>
      </select>
    </label>
  {/if}
  {#each rows.list as row, index (row)}
    <div
      role="group"
      aria-label={t('Condition {value}', { value: index + 1 })}
      class="flex flex-wrap items-center gap-2 rounded-card border bg-background/60 p-3"
    >
      <span class="w-12 font-semibold">{index === 0 ? t('When') : rows.any ? t('or') : t('and')}</span>
      <select class="field w-auto max-w-52" aria-label={t('Request part')} bind:value={row.field}>
        {#each Object.entries(fieldNames) as [value, label] (value)}
          <option {value}>{label}</option>
        {/each}
      </select>
      {#if row.field.endsWith(':')}
        <input class="field w-32" aria-label={t('Name')} placeholder={t('name')} required bind:value={row.name} />
      {/if}
      <select class="field w-auto max-w-56" aria-label={t('Comparison')} bind:value={row.operator}>
        {#each Object.entries(operatorNames) as [value, label] (value)}
          {#if fits(value, row.field) || value === row.operator}
            <option value={value as Operator}>{label}</option>
          {/if}
        {/each}
      </select>
      {#if needsValue(row)}
        <input
          class="field min-w-40 flex-1 basis-40 font-mono text-xs/5"
          aria-label={t('Value')}
          placeholder={row.operator.endsWith('in') ? 'a, b, c' : ''}
          type={row.operator.endsWith('than') ? 'number' : 'text'}
          step="any"
          required
          bind:value={() => row.value, (value) => (row.value = String(value ?? ''))}
        />
        {#if !row.operator.endsWith('than') && row.field !== 'ip'}
          <label class="flex items-center gap-2">
            <input type="checkbox" bind:checked={row.ignoreCase} /> {t('Ignore case')}
          </label>
        {/if}
      {/if}
      {#if holds(index) !== undefined}
        <span class={holds(index) ? 'text-success' : 'text-danger'}>
          {holds(index) ? t('✓ fits') : t('✕ does not fit')}
        </span>
      {/if}
      <Button
        variant="ghost"
        class="ml-auto px-2.5"
        aria-label={t('Remove condition {value}', { value: index + 1 })}
        disabled={rows.list.length === 1}
        onclick={() => {
          rows.list.splice(index, 1);
          save();
        }}><X class="size-4" aria-hidden="true" /></Button
      >
    </div>
  {/each}
  <Button
    variant="outline"
    onclick={() => {
      rows.list.push(emptyRow());
      save();
    }}>{t('Add a condition')}</Button
  >
</fieldset>

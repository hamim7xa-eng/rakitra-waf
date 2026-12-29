<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The language of the panel, the language of reports, and the time zone. Each person chooses, and
     this browser remembers it. -->
<script lang="ts">
  import Clock from '@lucide/svelte/icons/clock';
  import FileText from '@lucide/svelte/icons/file-text';
  import Languages from '@lucide/svelte/icons/languages';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatExact } from '$lib/format';
  import { language, languages, reportLanguage, t, timeZone } from '$lib/i18n';
  import { stored } from '$lib/stored';

  let reports = $state<string>(reportLanguage());
  let blocked = $state(false);
  let saved = $state(false);
  const own = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const zones = [...new Set(['UTC', ...Intl.supportedValuesOf('timeZone')])];

  /** Texts and times are made while the page loads, so it has to load again. */
  function change(name: string, value: string | undefined) {
    if (stored.set(name, value)) location.reload();
    else blocked = true;
  }

  function changeReports() {
    saved = stored.set('report-language', reports);
    blocked = !saved;
  }
</script>

{#snippet options()}
  {#each languages as { code, name } (code)}<option value={code} lang={code}>{name}</option>{/each}
{/snippet}

<Title
  text={t('Language and time')}
  about={t('Only for you, in this browser. Your colleagues choose their own.')}
/>
<div class="space-y-4">
  {#if blocked}
    <Notice kind="danger">
      {t('Your browser does not let this page remember a choice. Allow it to store data for this site, then try again.')}
    </Notice>
  {/if}
  <Section
    icon={Languages}
    title={t('Language of the panel')}
    about={t('For menus, buttons, and explanations. Names, notes, and technical words such as SQL injection stay as they are.')}
  >
    <Field
      label={t('Language')}
      hint={t('The command line, the terminal screens, the log, and the documentation are always in English. So are the answers of the AI Advisor. The AI chat answers in the language of your question.')}
    >
      {#snippet control(id)}
        <select
          {id}
          class="field max-w-md"
          value={language}
          onchange={(event) => change('language', event.currentTarget.value)}
        >
          {@render options()}
        </select>
      {/snippet}
    </Field>
  </Section>
  <Section
    icon={FileText}
    title={t('Language of reports')}
    about={t('For reports of incidents that you download here. It can be another language, because others read them.')}
  >
    <Field label={t('Language of reports')}>
      {#snippet control(id)}
        <select {id} class="field max-w-md" bind:value={reports} onchange={changeReports}>
          {@render options()}
        </select>
      {/snippet}
    </Field>
    {#if saved}<p role="status" class="text-success">{t('✓ Saved. Your next report has this language.')}</p>{/if}
  </Section>
  <Section
    icon={Clock}
    title={t('Time zone')}
    about={t('The server keeps all times in UTC. This panel and your reports show them in your own time.')}
  >
    <Field
      label={t('Time zone')}
      hint={t('Now it is {time} there.', { time: formatExact(Date.now()) })}
    >
      {#snippet control(id)}
        <select
          {id}
          class="field max-w-md"
          value={timeZone ?? ''}
          onchange={(event) => change('time-zone', event.currentTarget.value || undefined)}
        >
          <option value="">{t('Same as this computer ({zone})', { zone: own })}</option>
          {#each zones as zone (zone)}<option>{zone}</option>{/each}
        </select>
      {/snippet}
    </Field>
  </Section>
</div>

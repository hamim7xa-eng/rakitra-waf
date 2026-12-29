<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The quick test of W19. Nothing is sent to the application. -->
<script lang="ts">
  import FlaskConical from '@lucide/svelte/icons/flask-conical';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import { placeText } from '$lib/events';
  import { t } from '$lib/i18n';

  type Props = {
    /** Throws when the rule cannot be read. */
    settings: () => Promise<Schemas['RuleConfig']>;
    ontest: (results: Schemas['Comparison'][]) => void;
  };
  let { settings, ontest }: Props = $props();
  let method = $state('GET');
  let target = $state('/');
  let headers = $state('');
  let body = $state('');
  let client = $state('');
  let result = $state.raw<Schemas['RuleTrial']>();
  let error = $state('');
  let busy = $state(false);

  async function run() {
    busy = true;
    error = '';
    result = undefined;
    const lines = headers.split('\n').filter((line) => line.trim());
    const pairs = lines.map((line) => {
      const [name = '', ...value] = line.split(':');
      return [name.trim(), value.join(':').trim()] as [string, string];
    });
    try {
      const rule = await settings();
      const request = { method, target, headers: pairs, body, client: client || null };
      result = await ask(api.POST('/api/v1/rule-test', { body: { ...request, settings: rule } }));
      ontest(result.comparisons);
    } catch (problem) {
      error = message(problem);
      ontest([]);
    } finally {
      busy = false;
    }
  }
  const enter = (event: KeyboardEvent) => {
    if (event.key !== 'Enter' || !(event.target instanceof HTMLInputElement)) return;
    // It must not send the form around it.
    event.preventDefault();
    void run();
  };
</script>

<Section
  icon={FlaskConical}
  title={t('Try it on one request')}
  about={t('Write a request and see whether this rule matches it. Nothing is sent to your application.')}
>
  <div class="grid gap-4 sm:grid-cols-[8rem_1fr_12rem]" role="presentation" onkeydown={enter}>
    <Field label={t('Method')}>
      {#snippet control(id)}
        <select {id} class="field" bind:value={method}>
          {#each ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'] as name (name)}
            <option>{name}</option>
          {/each}
        </select>
      {/snippet}
    </Field>
    <Field label={t('Page address')} placeholder="/search?q=a" bind:value={target} />
    <Field label={t('IP of the visitor')} placeholder={t('optional')} bind:value={client} />
  </div>
  <div class="mt-4 grid gap-4 sm:grid-cols-2">
    <Field label={t('Headers')} hint={t('One per line, such as Content-Type: application/json')}>
      {#snippet control(id)}
        <textarea {id} class="field py-2 font-mono text-xs/5" rows="3" bind:value={headers}></textarea>
      {/snippet}
    </Field>
    <Field label={t('Body')}>
      {#snippet control(id)}
        <textarea {id} class="field py-2 font-mono text-xs/5" rows="3" bind:value={body}></textarea>
      {/snippet}
    </Field>
  </div>
  <div class="mt-4 flex flex-wrap items-center gap-4">
    <Button variant="outline" disabled={busy} onclick={run}>{t('Try it')}</Button>
    <div role="status" class="min-w-0 flex-1 wrap-anywhere">
      {#if result?.matched}
        <span class="font-semibold text-success">{t('✓ This rule matches')}</span>
        {#if result.location}{t('in {location}', { location: placeText(result.location) })}{/if}
      {:else if result}
        <span class="font-semibold">{t('✕ This rule does not match')}</span>
      {/if}
      {#if error}<span class="whitespace-pre-wrap text-danger">✕ {error}</span>{/if}
    </div>
  </div>
</Section>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Asks the server whether an upstream answers. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = {
    settings: Schemas['AppConfig'];
    address: string;
    label: string;
    text?: string;
    onanswer?: (address: string, answer: Schemas['UpstreamAnswer']) => void;
  };
  let { settings, address, label, text = t('Test'), onanswer }: Props = $props();
  let busy = $state(false);
  /** Only shown as long as it is about what is written. */
  let result = $state.raw<{ about: string; answer: Schemas['UpstreamAnswer'] }>();
  const about = $derived(
    JSON.stringify([address.trim(), settings.upstream_tls, settings.upstream_http2]),
  );
  const answer = $derived(result?.about === about ? result.answer : undefined);

  async function test() {
    const asked = about;
    const place = address.trim();
    busy = true;
    try {
      const body = { settings: $state.snapshot(settings) as Schemas['AppConfig'], address };
      result = { about: asked, answer: await ask(api.POST('/api/v1/upstream-test', { body })) };
      onanswer?.(place, result.answer);
    } catch (problem) {
      result = { about: asked, answer: { problem: message(problem) } };
    } finally {
      busy = false;
    }
  }
</script>

<Button variant="outline" aria-label={label} disabled={busy || !address.trim()} onclick={test}>
  {busy ? t('Testing…') : text}
</Button>
<span role="status" class="min-w-0 wrap-anywhere empty:hidden">
  {#if answer?.problem}
    <span class={answer.status ? 'text-warning' : 'text-danger'}>
      {answer.status ? '⚠' : '✕'}
      {said(answer.problem)}
    </span>
  {:else if answer}
    <span class="text-success">{t('✓ {milliseconds} ms', { milliseconds: answer.milliseconds })}</span> (HTTP {answer.status})
  {/if}
</span>

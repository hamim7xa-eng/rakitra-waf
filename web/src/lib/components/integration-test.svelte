<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Sends a message with the settings that are in use. -->
<script lang="ts">
  import { api, ask, message } from '$lib/api/client';
  import Button from '$lib/components/ui/button.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Props = { target: string; label: string; refresh: () => Promise<void> };
  let { target, label, refresh }: Props = $props();
  let busy = $state(false);
  let done = $state('');
  let error = $state('');

  async function send() {
    busy = true;
    done = error = '';
    try {
      const body = { target };
      done = said((await ask(api.POST('/api/v1/integrations/test', { body }))).message);
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
    await refresh();
  }
</script>

<Button
  variant="outline"
  disabled={busy}
  aria-label={t('Send a test message to {label}', { label })}
  onclick={send}
>
  {busy ? t('Sending…') : t('Send a test message')}
</Button>
{#if done}<Notice kind="success" class="mt-2">{done}</Notice>{/if}
{#if error}<Notice kind="danger" class="mt-2">{error}</Notice>{/if}

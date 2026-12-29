<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W00: what people should know about, since the service started. -->
<script lang="ts">
  import BellIcon from '@lucide/svelte/icons/bell';
  import { api, ask } from '$lib/api/client';
  import { badge } from '$lib/badges';
  import Badge from '$lib/components/ui/badge.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import { formatTime } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  const SEEN = 'rakitra-waf-alerts-seen';
  const alerts = new Resource(() => ask(api.GET('/api/v1/alerts')));
  let open = $state(false);
  let seen = $state(stored());
  const fresh = $derived((alerts.data ?? []).filter((alert) => alert.time > seen).length);

  function stored(): number {
    try {
      return Number(localStorage.getItem(SEEN) ?? 0);
    } catch {
      // Storage may be blocked. Everything then counts as new after a reload.
      return 0;
    }
  }

  $effect(() => {
    const timer = setInterval(alerts.refresh, 30_000);
    return () => clearInterval(timer);
  });

  function show() {
    open = true;
    void alerts.refresh();
  }

  function close() {
    open = false;
    seen = alerts.data?.[0]?.time ?? seen;
    try {
      localStorage.setItem(SEEN, String(seen));
    } catch {
      // See stored().
    }
  }
</script>

<Button
  variant="ghost"
  class="px-2.5 font-normal"
  aria-label={fresh ? t('Notifications, {fresh} new', { fresh }) : t('Notifications')}
  onclick={show}
>
  <BellIcon size={18} aria-hidden="true" />
  {#if fresh}<span class="font-semibold text-danger" aria-hidden="true">{fresh}</span>{/if}
</Button>

{#if open}
  <Dialog title={t('Notifications')} onclose={close} drawer>
    <Load resource={alerts} empty={t('No notifications since the service started.')}>
      {#snippet children(list)}
        <ul class="divide-y">
          {#each list as alert, index (index)}
            <li class="space-y-1 py-3">
              <p class="flex flex-wrap items-center gap-2 text-muted-foreground">
                <Badge name={badge(alert.kind === 'block' ? 'blocked' : alert.kind)} />
                {formatTime(alert.time)}
              </p>
              <p class="wrap-anywhere">{said(alert.text)}</p>
            </li>
          {/each}
        </ul>
      {/snippet}
    </Load>
  </Dialog>
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Card from '$lib/components/ui/card.svelte';
  import { t } from '$lib/i18n';

  type Props = { label: string; value: string; delta?: string; note?: string };
  let { label, value, delta, note }: Props = $props();
</script>

<Card class="min-w-0">
  <p class="text-muted-foreground">{label}</p>
  <p class="mt-1 text-section-title font-semibold">{value}</p>
  {#if delta}
    <p class="mt-1 text-muted-foreground">
      {delta}<span class="sr-only"> {t('compared with the previous period')}</span>
    </p>
  {/if}
  {#if note}<p class="mt-1 text-xs/4 text-muted-foreground">{note}</p>{/if}
</Card>

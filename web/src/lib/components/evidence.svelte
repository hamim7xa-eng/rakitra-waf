<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The value that a rule matched, with the matching part marked. -->
<script lang="ts">
  import type { Schemas } from '$lib/api/client';
  import { t } from '$lib/i18n';

  let { reason }: { reason: Schemas['Reason'] } = $props();
</script>

{#if reason.matched}
  <p
    class="rounded-control border bg-background p-3 font-mono text-xs/5 break-all whitespace-pre-wrap"
  >{reason.before}<mark class="rounded-sm bg-primary/30 px-0.5 font-semibold text-foreground"
      >{reason.matched}</mark
    >{reason.after}</p>
{:else}
  <p class="text-muted-foreground">{t('The value was not recorded, or was deleted already.')}</p>
{/if}

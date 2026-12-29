<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Stat from '$lib/components/stat.svelte';
  import { change, milliseconds, short, type Statistics } from '$lib/statistics';
  import { t } from '$lib/i18n';

  let { data }: { data: Statistics } = $props();
  const now = $derived(data.totals);
  const before = $derived(data.previous);
  const errors = $derived(now.client_errors + now.server_errors);
  const errorsBefore = $derived(before ? before.client_errors + before.server_errors : undefined);
</script>

<div class="grid grid-cols-2 gap-4 lg:grid-cols-3">
  <Stat label={t('Request')} value={short(now.requests)} delta={change(now.requests, before?.requests)} />
  <Stat label={t('Blocked')} value={short(now.blocked)} delta={change(now.blocked, before?.blocked)} />
  <Stat label={t('Flagged')} value={short(now.flagged)} delta={change(now.flagged, before?.flagged)} />
  <Stat
    label={t('Error 4xx/5xx')}
    value="{short(now.client_errors)} / {short(now.server_errors)}"
    delta={change(errors, errorsBefore)}
    note={t('Excluding blocked requests')}
  />
  <Stat
    label={t('Inspection p99')}
    value={milliseconds(now.inspection?.p99)}
    note="p50 {milliseconds(now.inspection?.p50)} · p95 {milliseconds(now.inspection?.p95)}"
  />
  <Stat
    label={t('Response time p99')}
    value={milliseconds(now.total?.p99)}
    note="p50 {milliseconds(now.total?.p50)} · p95 {milliseconds(now.total?.p95)}"
  />
</div>

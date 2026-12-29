<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The numbers on top of W03, grouped by what they say. -->
<script lang="ts">
  import Card from '$lib/components/ui/card.svelte';
  import type { Schemas } from '$lib/api/client';
  import { change, milliseconds, share, short, type Statistics } from '$lib/statistics';
  import Activity from '@lucide/svelte/icons/activity';
  import ShieldCheck from '@lucide/svelte/icons/shield-check';
  import Users from '@lucide/svelte/icons/users';
  import { t } from '$lib/i18n';

  /** The audience may arrive later. */
  let { data, audience }: { data: Statistics; audience?: Schemas['Audience'] } = $props();
  const now = $derived(data.totals);
  const before = $derived(data.previous);
  const about = (value: number | undefined) => (value === undefined ? '…' : short(value));

  const groups = $derived([
    {
      title: t('Traffic'),
      icon: Users,
      figures: [
        {
          label: t('Requests'),
          value: short(now.requests),
          note: change(now.requests, before?.requests),
        },
        { label: t('Visitors'), value: about(audience?.visitors), note: t('Estimate') },
        { label: t('Unique IPs'), value: about(audience?.addresses), note: t('Estimate') },
      ],
    },
    {
      title: t('Protection'),
      icon: ShieldCheck,
      figures: [
        { label: t('Blocked'), value: short(now.blocked), note: change(now.blocked, before?.blocked) },
        { label: t('Flagged'), value: short(now.flagged), note: change(now.flagged, before?.flagged) },
        { label: t('Attacking IPs'), value: about(audience?.attackers), note: '' },
      ],
    },
    {
      title: t('Health'),
      icon: Activity,
      figures: [
        {
          label: t('4xx errors'),
          value: share(now.client_errors, now.requests),
          note: short(now.client_errors),
        },
        {
          label: t('5xx errors'),
          value: share(now.server_errors, now.requests),
          note: short(now.server_errors),
        },
        { label: t('Added delay'), value: milliseconds(now.inspection?.p99), note: 'p99' },
      ],
    },
  ]);
</script>

<div class="grid gap-4 xl:grid-cols-3">
  {#each groups as group (group.title)}
    <Card class="min-w-0">
      <h2 class="flex items-center gap-2 text-muted-foreground">
        <group.icon class="size-4 text-brand" aria-hidden="true" />
        {group.title}
      </h2>
      <dl class="mt-3 grid grid-cols-3 divide-x">
        {#each group.figures as { label, value, note } (label)}
          <div class="min-w-0 px-3 first:pl-0 last:pr-0">
            <dt class="truncate text-xs/4 text-muted-foreground">{label}</dt>
            <dd class="mt-1 truncate text-section-title font-semibold tabular-nums">{value}</dd>
            <dd class="mt-1 min-h-4 truncate text-xs/4 text-muted-foreground">
              {note}{#if /^[▲▼]/.test(note)}<span class="sr-only">
                  {t('compared with the previous period')}</span
                >{/if}
            </dd>
          </div>
        {/each}
      </dl>
    </Card>
  {/each}
</div>

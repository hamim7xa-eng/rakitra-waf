<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { cn } from '$lib/utils';
  import { t } from '$lib/i18n';

  let { rows, class: className }: { rows: string[]; class?: string } = $props();
  // Scanners need an empty border of four modules, and dark on light in every theme.
  const size = $derived(rows.length + 8);
  const path = $derived(
    rows
      .flatMap((row, y) => [...row].map((dark, x) => (dark === '1' ? `M${x + 4} ${y + 4}h1v1h-1z` : '')))
      .join(''),
  );
</script>

<svg
  role="img"
  aria-label={t('QR code for your authenticator app')}
  viewBox="0 0 {size} {size}"
  class={cn('size-56 rounded-control', className)}
  shape-rendering="crispEdges"
>
  <rect width={size} height={size} fill="#fff" />
  <path d={path} fill="#000" />
</svg>

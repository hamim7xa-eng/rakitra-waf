<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The server sends the file while it makes it, so it does not have to fit in the browser. -->
<script lang="ts">
  import { t } from '$lib/i18n';
  type Props = {
    path: string;
    /** Parts of the query. Empty ones are left out. */
    query: Record<string, string | number | null>;
  };
  let { path, query }: Props = $props();
  const href = $derived.by(() => {
    const given = Object.entries(query).filter(([, value]) => value !== null && value !== '');
    return `${path}?${new URLSearchParams(given.map(([name, value]) => [name, String(value)]))}`;
  });
</script>

<a
  {href}
  download
  class="inline-flex min-h-10 shrink-0 items-center justify-center rounded-control border bg-card px-4 font-semibold whitespace-nowrap hover:bg-background"
>
  {t('Export JSON')}
</a>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- An example for the configuration file. -->
<script lang="ts">
  import CopyButton from '$lib/components/copy-button.svelte';
  import { t } from '$lib/i18n';

  let { text }: { text: string } = $props();
</script>

<div class="flex flex-wrap items-start gap-3 rounded-control border bg-background p-3">
  <pre class="min-w-0 flex-1 basis-64 overflow-x-auto py-1 font-mono text-xs/5">{text}</pre>
  <CopyButton {text} label={t('Copy')} />
</div>

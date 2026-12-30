<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Button from '$lib/components/ui/button.svelte';
  import Check from '@lucide/svelte/icons/check';
  import Copy from '@lucide/svelte/icons/copy';
  import { t } from '$lib/i18n';

  type Props = { text: string; label: string; class?: string };
  let { text, label, class: className }: Props = $props();
  let result = $state<'copied' | 'blocked'>();

  const said = $derived(
    { copied: t('Copied'), blocked: t('Select and copy it'), none: '' }[result ?? 'none'],
  );

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      result = 'copied';
    } catch {
      result = 'blocked';
    }
    setTimeout(() => (result = undefined), 2500);
  }
</script>

<Button variant="outline" class={className} onclick={copy}>
  {#if result === 'copied'}
    <Check class="size-4 text-success" aria-hidden="true" />
  {:else}
    <Copy class="size-4" aria-hidden="true" />
  {/if}
  {said || label}
</Button>
<!-- Outside the button: inside, browsers leave its text out of the name of the button. -->
<span role="status" class="sr-only">{said}</span>

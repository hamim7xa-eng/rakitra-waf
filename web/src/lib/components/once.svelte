<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Shows a secret that the server does not show again. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import CopyButton from '$lib/components/copy-button.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import { t } from '$lib/i18n';

  type Props = { title: string; secret: string; about: string; onclose: () => void; children?: Snippet };
  let { title, secret, about, onclose, children }: Props = $props();
</script>

<Dialog {title} {onclose} keep>
  <div class="space-y-4">
    <p>{about}</p>
    <div class="flex flex-wrap items-center gap-3 rounded-control border bg-background p-3">
      <p class="min-w-0 flex-1 basis-56 font-mono text-xs/5 break-all select-all">{secret}</p>
      <CopyButton text={secret} label={t('Copy')} />
    </div>
    {@render children?.()}
    <div class="flex justify-end"><Button onclick={onclose}>{t('I have saved it')}</Button></div>
  </div>
</Dialog>

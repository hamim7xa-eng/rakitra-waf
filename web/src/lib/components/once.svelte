<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Shows a secret that the server does not show again. -->
<script lang="ts">
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';

  type Props = { title: string; secret: string; about: string; onclose: () => void };
  let { title, secret, about, onclose }: Props = $props();
  let copied = $state('');

  async function copy() {
    try {
      await navigator.clipboard.writeText(secret);
      copied = 'Copied.';
    } catch {
      copied = 'The browser blocked copying. Select the text yourself.';
    }
  }
</script>

<Dialog {title} {onclose} keep>
  <div class="space-y-4">
    <p>{about}</p>
    <p class="rounded-control border bg-background p-3 font-mono text-xs/4 break-all select-all">
      {secret}
    </p>
    <div class="flex flex-wrap items-center justify-end gap-2">
      <span role="status" class="flex-1 text-muted-foreground">{copied}</span>
      <Button variant="outline" onclick={copy}>Copy</Button>
      <Button onclick={onclose}>I have saved it</Button>
    </div>
  </div>
</Dialog>

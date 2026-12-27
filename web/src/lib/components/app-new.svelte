<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Adds an application with the settings of another one. -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { noExtras, type Settings } from '$lib/apps';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { router } from '$lib/router.svelte';

  /** `base` is the application whose settings are copied. */
  let { base, onclose }: { base: Settings; onclose: () => void } = $props();
  let name = $state('');
  let domains = $state<string[]>([]);
  // svelte-ignore state_referenced_locally
  let upstreams = $state(base.upstreams.map((item) => item.address));
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');

  const send: Send = (step) => {
    const settings: Schemas['AppConfig'] = {
      ...base,
      name: name.trim(),
      domains,
      upstreams: upstreams.map(
        (address) =>
          base.upstreams.find((item) => item.address === address) ?? {
            address,
            weight: 1,
            backup: false,
          },
      ),
      mode: base.mode === 'block' ? 'block' : 'detect',
    };
    const body = { settings, profile: null, ...noExtras(), revision: null, note: '', ...step };
    return ask(api.POST('/api/v1/apps', { body }));
  };

  async function preview(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

{#if plan}
  <Review
    title="Add application {name.trim()}"
    {plan}
    {send}
    onclose={() => (plan = undefined)}
    ondone={() => {
      onclose();
      router.go(`/apps/${name.trim()}`);
    }}
  />
{:else}
  <Dialog title="Duplicate {base.name}" {onclose}>
    <form onsubmit={preview} class="space-y-4">
      <Field
        label="Name"
        hint="Lowercase letters, numbers, and hyphens. Cannot be changed later."
        required
        maxlength={63}
        autocomplete="off"
        bind:value={name}
      />
      <Lines label="Domain" required placeholder="shop.example.com" bind:value={domains} />
      <Lines
        label="Upstream"
        hint="Your application's address: host:port, http://host, or https://host. One per line."
        required
        placeholder="127.0.0.1:3000"
        bind:value={upstreams}
      />
      <p class="text-muted-foreground">
        Other settings are copied from {base.name}. Rules that apply only to {base.name} are not copied.
      </p>
      {#if error}
        <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
      {/if}
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={onclose}>Cancel</Button>
        <Button type="submit" disabled={busy}>Review changes</Button>
      </div>
    </form>
  </Dialog>
{/if}

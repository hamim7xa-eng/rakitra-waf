<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Visits an application through the proxy, and shows whether it is protected (W05, W06). -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import EventDetail from '$lib/components/event-detail.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import { session } from '$lib/session.svelte';

  let { name }: { name: string } = $props();
  let result = $state.raw<Schemas['AppCheck']>();
  let busy = $state(false);
  let error = $state('');
  let open = $state('');
  const requests = $derived(
    result ? [['Normal visit', result.visit] as const, ['Sample attack', result.attack] as const] : [],
  );

  async function check() {
    busy = true;
    error = '';
    try {
      result = await ask(api.POST('/api/v1/apps/{name}/check', { params: { path: { name } } }));
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }
</script>

<Card>
  <div class="flex flex-wrap items-center justify-between gap-4">
    <h2 class="text-section-title font-semibold">Test the application</h2>
    <Button variant="outline" disabled={busy} onclick={check}>
      {busy ? 'Testing…' : result ? 'Test again' : 'Test now'}
    </Button>
  </div>
  <p class="mt-2 text-muted-foreground">
    Checks DNS, opens the front page through Rakitra WAF, then sends a harmless sample attack. In
    detect mode, the sample also reaches the application.
  </p>
  {#if error}<Notice kind="danger" class="mt-4">{error}</Notice>{/if}
  {#if result}
    <dl role="status" class="mt-4 space-y-3">
      {#each result.domains as { domain, addresses, here } (domain)}
        <div>
          <dt class="font-semibold wrap-anywhere">DNS {domain}</dt>
          <dd class="wrap-anywhere">
            {#if here}
              <span class="text-success">✓</span> Points to this server ({addresses.join(', ')})
            {:else if addresses.length}
              <span class="text-warning">⚠</span> Points to {addresses.join(', ')}. Make sure that is
              this server's public address, or a CDN in front of it.
            {:else}
              <span class="text-danger">✕</span> Not found. Create a DNS record that points to this
              server's public address.
            {/if}
          </dd>
        </div>
      {/each}
      {#each requests as [title, request] (title)}
        <div>
          <dt class="font-semibold">{title}</dt>
          <dd class="wrap-anywhere">
            <span class={request.passed ? 'text-success' : 'text-danger'}>
              {request.passed ? '✓' : '✕'}
            </span>
            {request.message}{#if request.milliseconds != null}, {request.milliseconds} ms{/if}.
            {#if request.event && session.can('events:read')}
              <button type="button" class="link" onclick={() => (open = request.event ?? '')}>
                View event
              </button>
            {/if}
          </dd>
        </div>
      {/each}
    </dl>
  {/if}
</Card>
{#if open}<EventDetail id={open} onclose={() => (open = '')} />{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import Once from '$lib/components/once.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Notice from '$lib/components/ui/notice.svelte';

  type Props = { metrics?: Schemas['Metrics'] | null; refresh: () => Promise<void> };
  let { metrics, refresh }: Props = $props();
  // What is typed stays when the state is loaded again.
  let enabled = $state(untrack(() => Boolean(metrics)));
  let listen = $state(untrack(() => metrics?.listen ?? '127.0.0.1:9100'));
  let token = $state('keep');
  let plan = $state.raw<Schemas['Plan']>();
  let error = $state('');
  let done = $state('');
  let created = $state('');

  const send: Send = async (step) => {
    const body = { enabled, listen, token, ...step };
    const answer = await ask(api.POST('/api/v1/integrations/metrics', { body }));
    created = answer.token ?? '';
    return answer.plan;
  };

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = done = '';
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    }
  }

  async function saved(text: string) {
    done = text;
    token = 'keep';
    await refresh();
    // The address is opened right after the change.
    setTimeout(refresh, 1000);
  }

  const example = $derived(
    [
      'scrape_configs:',
      '  - job_name: rakitra-waf',
      ...(metrics?.token ? ['    authorization: {credentials_file: /path/to/token}'] : []),
      `    static_configs: [{targets: ['${metrics?.listen}']}]`,
    ].join('\n'),
  );
</script>

<div class="space-y-4">
  {#if done}<Notice kind="success">{done}</Notice>{/if}
  {#if metrics?.error}
    <Notice kind="danger">Cannot open address {metrics.listen}: {metrics.error}</Notice>
  {/if}
  <Card>
    <form onsubmit={save} class="space-y-4">
      <Check label="Open the /metrics endpoint" bind:checked={enabled} />
      {#if enabled}
        <div class="grid gap-4 sm:grid-cols-2">
          <Field
            label="Address"
            hint="IP and port. Use 127.0.0.1 if Prometheus runs on this server."
            required
            bind:value={listen}
          />
          <Field
            label="Token"
            hint="Required if other computers can reach the address. The connection does not use TLS."
          >
            {#snippet control(id)}
              <select {id} class="field" bind:value={token}>
                <option value="keep">
                  {metrics?.token ? 'Keep the current one' : 'No token'}
                </option>
                <option value="new">Create a new token</option>
                {#if metrics?.token}<option value="none">Remove token</option>{/if}
              </select>
            {/snippet}
          </Field>
        </div>
      {/if}
      {#if error}<Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>{/if}
      <div class="flex justify-end"><Button type="submit">Save</Button></div>
    </form>
  </Card>
  {#if metrics}
    <Card class="space-y-2">
      <h2 class="font-semibold">
        {metrics.listening ? '✓ Ready to scrape' : '◐ Not open yet'}
      </h2>
      <p>Example section for prometheus.yml:</p>
      <pre class="overflow-x-auto rounded-control border p-3 font-mono text-xs/5">{example}</pre>
    </Card>
  {/if}
</div>

{#if plan}
  <Review title="Metrics" {plan} {send} onclose={() => (plan = undefined)} ondone={saved} />
{/if}
{#if created && !plan}
  <Once
    title="Metrics token"
    secret={created}
    about="Shown only once. Save it in the file that Prometheus reads."
    onclose={() => (created = '')}
  />
{/if}

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W05 -->
<script lang="ts">
  import { api, ask, message, type Schemas } from '$lib/api/client';
  import { noExtras, type Settings } from '$lib/apps';
  import AppCheck from '$lib/components/app-check.svelte';
  import Review, { type Send } from '$lib/components/review.svelte';
  import TlsSource from '$lib/components/tls-source.svelte';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import UpstreamTest from '$lib/components/upstream-test.svelte';
  import { router } from '$lib/router.svelte';

  let { options }: { options: Schemas['AppOptions'] } = $props();
  const steps = ['Address', 'Type', 'Certificate', 'Protection', 'Test'];
  let step = $state(0);
  let name = $state('');
  let domains = $state<string[]>([]);
  let upstreams = $state([{ address: '' }]);
  let http2 = $state(false);
  let behind = $state(false);
  let proxies = $state<string[]>([]);
  let profile = $state<Schemas['Profile']>('general');
  let tls = $state<Settings['tls']>(null);
  let extras = $state(noExtras());
  let mode = $state<'block' | 'detect'>('block');
  let plan = $state.raw<Schemas['Plan']>();
  let busy = $state(false);
  let error = $state('');
  let done = $state('');
  const kind = $derived(options.profiles.find((item) => item.id === profile));

  const settings: Schemas['AppConfig'] = $derived({
    name: name.trim(),
    domains,
    upstreams: upstreams.map(({ address }) => ({
      address: address.trim(),
      weight: 1,
      backup: false,
    })),
    upstream_http2: http2,
    client_ip: { header: 'x-forwarded-for', trusted_proxies: behind ? proxies : [] },
    tls,
    mode,
  });

  const send: Send = (choice) => {
    const body = { settings, profile, ...extras, revision: null, note: '', ...choice };
    return ask(api.POST('/api/v1/apps', { body: $state.snapshot(body) as Schemas['AppChange'] }));
  };

  async function next(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    if (step < 3) {
      step += 1;
      return;
    }
    busy = true;
    try {
      plan = await send({ dry_run: true, accept_loosening: false });
    } catch (problem) {
      error = message(problem);
    } finally {
      busy = false;
    }
  }

  function finish(text: string) {
    done = text;
    // The key is not needed any longer.
    extras = noExtras();
    step = 4;
  }
</script>

<ol class="mb-4 flex flex-wrap gap-x-6 gap-y-1">
  {#each steps as label, index (label)}
    <li
      aria-current={index === step ? 'step' : undefined}
      class={index === step ? 'font-semibold text-brand' : 'text-muted-foreground'}
    >
      {index < step ? '✓' : index + 1}
      {label}
    </li>
  {/each}
</ol>
{#if step === 4}
  <div class="space-y-4">
    <Notice kind="success">{done}</Notice>
    <Card>
      <h2 class="mb-2 text-section-title font-semibold">Point your DNS</h2>
      <p>
        In your DNS manager, create an A record (and AAAA for IPv6) for
        <strong class="wrap-anywhere">{domains.join(', ')}</strong> with this server's public
        address. DNS changes can take a while to show up everywhere.
      </p>
      {#if tls?.acme}
        <p class="mt-2">The certificate is requested once the domain points here.</p>
      {/if}
    </Card>
    <AppCheck name={settings.name} />
    <div class="flex justify-end">
      <Button onclick={() => router.go(`/apps/${settings.name}`)}>Open application</Button>
    </div>
  </div>
{:else}
  <form onsubmit={next}>
    <Card class="space-y-4">
      {#if step === 0}
        <Field
          label="Name"
          hint="Lowercase letters, numbers, and hyphens. Cannot be changed later."
          required
          maxlength={63}
          pattern="[a-z0-9]([a-z0-9\-]*[a-z0-9])?"
          autocomplete="off"
          bind:value={name}
        />
        <Lines label="Domain" required placeholder="shop.example.com" bind:value={domains} />
        <fieldset class="space-y-2">
          <legend class="font-semibold">Upstream</legend>
          <p class="text-muted-foreground">
            Your application's address: host:port, http://host, or https://host.
          </p>
          {#each upstreams as upstream, index (index)}
            <div class="flex flex-wrap items-center gap-2">
              <input
                class="field min-w-0 flex-1 basis-60 font-mono text-xs/5"
                aria-label="Upstream address {index + 1}"
                placeholder="127.0.0.1:3000"
                required
                bind:value={upstream.address}
              />
              <UpstreamTest
                {settings}
                address={upstream.address}
                label="Test upstream connection {index + 1}"
              />
              {#if upstreams.length > 1}
                <Button
                  variant="outline"
                  aria-label="Delete upstream {index + 1}"
                  onclick={() => upstreams.splice(index, 1)}>Delete</Button
                >
              {/if}
            </div>
          {/each}
          <Button variant="outline" onclick={() => upstreams.push({ address: '' })}>
            + Upstream
          </Button>
        </fieldset>
        <Check
          label="Upstream uses HTTP/2, for example gRPC"
          bind:checked={http2}
        />
        <fieldset>
          <legend class="mb-1 font-semibold">Is there a CDN or proxy in front of Rakitra WAF?</legend>
          <div class="flex gap-6">
            <label class="flex items-center gap-2">
              <input type="radio" name="proxy" value={false} bind:group={behind} /> No
            </label>
            <label class="flex items-center gap-2">
              <input type="radio" name="proxy" value={true} bind:group={behind} /> Ya
            </label>
          </div>
        </fieldset>
        {#if behind}
          <Lines
            label="Proxy addresses"
            hint="IP or CIDR, one per line. Only these proxies are trusted to report the visitor's IP."
            required
            placeholder="10.0.0.0/8"
            bind:value={proxies}
          />
        {/if}
      {:else if step === 1}
        <fieldset>
          <legend class="mb-3 text-section-title font-semibold">Application type</legend>
          <div class="grid gap-3 md:grid-cols-2">
            {#each options.profiles as item (item.id)}
              <label class="flex gap-2 rounded-control border p-3 has-checked:border-brand">
                <input
                  type="radio"
                  name="kind"
                  value={item.id}
                  bind:group={profile}
                  class="mt-1 self-start"
                />
                <span>
                  <span class="font-semibold">{item.title}</span>
                  <span class="mt-1 block text-muted-foreground">Adds rules for:</span>
                  {#each item.rules as rule (rule)}
                    <span class="block text-muted-foreground">• {rule}</span>
                  {/each}
                </span>
              </label>
            {/each}
          </div>
        </fieldset>
      {:else if step === 2}
        <TlsSource bind:tls bind:extras {options} />
      {:else}
        <fieldset>
          <legend class="mb-3 text-section-title font-semibold">Protection</legend>
          <div class="grid gap-3 md:grid-cols-2">
            <label class="flex gap-2 rounded-control border p-3 has-checked:border-brand">
              <input
                type="radio"
                name="mode"
                value="block"
                bind:group={mode}
                class="mt-1 self-start"
              />
              <span>
                <span class="font-semibold">Recommended</span>
                <span class="block text-muted-foreground">
                  Core rules, such as SQL injection and XSS, block according to their own mode.
                </span>
              </span>
            </label>
            <label class="flex gap-2 rounded-control border p-3 has-checked:border-brand">
              <input
                type="radio"
                name="mode"
                value="detect"
                bind:group={mode}
                class="mt-1 self-start"
              />
              <span>
                <span class="font-semibold">Record first</span>
                <span class="block text-muted-foreground">
                  All attacks are recorded but still passed to the application.
                </span>
              </span>
            </label>
          </div>
        </fieldset>
        <p>
          The {kind?.rules.length} rules of the {kind?.title} profile only record at first. The Blocking
          readiness page tells you when they are safe to block with.
        </p>
      {/if}
      {#if error}
        <Notice kind="danger"><p class="whitespace-pre-wrap">{error}</p></Notice>
      {/if}
      <div class="flex justify-end gap-2">
        {#if step === 0}
          <Button variant="outline" onclick={() => router.go('/apps')}>Cancel</Button>
        {:else}
          <Button variant="outline" onclick={() => (step -= 1)}>Back</Button>
        {/if}
        <Button type="submit" disabled={busy}>{step === 3 ? 'Review changes' : 'Next'}</Button>
      </div>
    </Card>
  </form>
{/if}
{#if plan}
  <Review
    title="Add application {settings.name}"
    {plan}
    {send}
    onclose={() => (plan = undefined)}
    ondone={finish}
  />
{/if}

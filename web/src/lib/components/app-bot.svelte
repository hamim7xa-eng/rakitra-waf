<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W11 -->
<script lang="ts">
  import Bot from '@lucide/svelte/icons/bot';
  import Hourglass from '@lucide/svelte/icons/hourglass';
  import Repeat from '@lucide/svelte/icons/repeat';
  import ScanEye from '@lucide/svelte/icons/scan-eye';
  import Shuffle from '@lucide/svelte/icons/shuffle';
  import type { Extras, Settings } from '$lib/apps';
  import ModeChoice from '$lib/components/mode-choice.svelte';
  import Amount from '$lib/components/ui/amount.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Methods from '$lib/components/ui/methods.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';

  type Props = { settings: Settings; extras: Extras };
  let { settings = $bindable(), extras = $bindable() }: Props = $props();

  const challenge = (on: boolean) =>
    (settings.challenge = on
      ? {
          mode: 'detect',
          when: 'suspicious',
          difficulty: 'medium',
          path: '/*',
          valid_seconds: 3600,
          captcha: null,
        }
      : null);
  const captcha = (on: boolean) => {
    if (!settings.challenge) return;
    settings.challenge.captcha = on
      ? { provider: 'turnstile', site_key: '', secret_file: null, verify_url: null }
      : null;
  };
  const behavior = (on: boolean) =>
    (settings.behavior = on
      ? {
          mode: 'detect',
          not_found: 30,
          errors: 50,
          seconds: 60,
          block_seconds: 600,
          action: 'block',
        }
      : null);
  const room = (on: boolean) =>
    (settings.waiting_room = on ? { max_visitors: 500, session_seconds: 600 } : null);
  const replay = (on: boolean) =>
    (settings.anti_replay = on
      ? { mode: 'detect', path: '/*', methods: ['POST'], valid_seconds: 300 }
      : null);
  const dynamic = (on: boolean) =>
    (settings.dynamic = on ? { path: '/*', html: true, js: false } : null);
</script>

{#snippet pick(
  label: string,
  hint: string,
  options: [string, string][],
  value: string,
  set: (value: string) => void,
)}
  <div>
    <p class="mb-1 font-semibold" aria-hidden="true">{label}</p>
    <div class="flex">
      <Choice
        {label}
        options={options.map(([value, label]) => ({ value, label }))}
        bind:value={() => value, set}
      />
    </div>
    <p class="mt-1 text-muted-foreground">{hint}</p>
  </div>
{/snippet}

<Section
  icon={Bot}
  title="Browser check"
  about="The visitor's browser solves a short calculation before it may continue. People hardly notice it. Programs without JavaScript do not get through."
>
  {#snippet action()}
    <Switch bare label="Browser check" checked={!!settings.challenge} onchange={challenge} />
  {/snippet}
  {#if settings.challenge}
    <ModeChoice bind:value={settings.challenge.mode} />
    {@render pick(
      'Who is checked',
      settings.challenge.when === 'always'
        ? 'Every visitor, once per period. Also stops search engines and apps.'
        : 'Only visitors that a rule, a limit, or their behavior made suspicious.',
      [
        ['suspicious', 'Suspicious visitors'],
        ['always', 'Everyone'],
      ],
      settings.challenge.when,
      (value) => {
        if (settings.challenge) settings.challenge.when = value as 'suspicious' | 'always';
      },
    )}
    {@render pick(
      'Difficulty',
      'Harder costs bots more, but old phones take longer too.',
      [
        ['low', 'Light'],
        ['medium', 'Medium'],
        ['high', 'Heavy'],
      ],
      settings.challenge.difficulty,
      (value) => {
        if (settings.challenge) settings.challenge.difficulty = value as 'low' | 'medium' | 'high';
      },
    )}
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Page"
        hint="/* means every page."
        required
        bind:value={settings.challenge.path}
      />
      <Amount
        label="Do not ask again for"
        kind="time"
        bind:value={settings.challenge.valid_seconds}
      />
    </div>
    <Switch
      label="Use a CAPTCHA instead"
      hint="From another company, with an account of your own. If it cannot be reached, the calculation takes its place."
      checked={!!settings.challenge.captcha}
      onchange={captcha}
    />
    {#if settings.challenge.captcha}
      {@render pick(
        'Provider',
        'Create a site there first. It gives you the two keys below.',
        [
          ['turnstile', 'Turnstile'],
          ['hcaptcha', 'hCaptcha'],
          ['recaptcha', 'reCAPTCHA'],
        ],
        settings.challenge.captcha.provider,
        (value) => {
          if (settings.challenge?.captcha)
            settings.challenge.captcha.provider = value as 'turnstile' | 'hcaptcha' | 'recaptcha';
        },
      )}
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label="Site key"
          hint="Visitors can see this one."
          required
          bind:value={settings.challenge.captcha.site_key}
        />
        <Field
          label="Secret key"
          type="password"
          autocomplete="off"
          hint={settings.challenge.captcha.secret_file
            ? 'Already saved. Fill in to replace it.'
            : 'Stored on the server and never shown again.'}
          bind:value={
            () => extras.secrets.captcha_secret ?? '',
            (value) => (extras.secrets.captcha_secret = value || null)
          }
        />
      </div>
    {/if}
  {/if}
</Section>

<Section
  icon={ScanEye}
  title="Suspicious behavior"
  about="Recognizes visitors who cause many errors, such as scanners that try hundreds of addresses that do not exist."
>
  {#snippet action()}
    <Switch bare label="Suspicious behavior" checked={!!settings.behavior} onchange={behavior} />
  {/snippet}
  {#if settings.behavior}
    <ModeChoice bind:value={settings.behavior.mode} />
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Pages that do not exist (404)"
        hint="How many one address may ask for. 0 does not count them."
        type="number"
        min="0"
        required
        bind:value={settings.behavior.not_found}
      />
      <Field
        label="Other errors"
        hint="How many one address may cause. 0 does not count them."
        type="number"
        min="0"
        required
        bind:value={settings.behavior.errors}
      />
      <Amount label="Within" kind="time" bind:value={settings.behavior.seconds} />
      <Amount label="Stop the visitor for" kind="time" bind:value={settings.behavior.block_seconds} />
    </div>
    {@render pick(
      'What happens then',
      settings.behavior.action === 'challenge'
        ? 'The visitor has to pass the browser check.'
        : 'All requests from that address are refused.',
      [
        ['block', 'Refuse'],
        ['challenge', 'Check the browser'],
      ],
      settings.behavior.action,
      (value) => {
        if (settings.behavior) settings.behavior.action = value as 'block' | 'challenge';
      },
    )}
  {/if}
</Section>

<Section
  icon={Hourglass}
  title="Waiting room"
  about="Lets in a limited number of visitors at once and shows the others a queue. For sales and other busy moments. Only works in Protect mode."
>
  {#snippet action()}
    <Switch bare label="Waiting room" checked={!!settings.waiting_room} onchange={room} />
  {/snippet}
  {#if settings.waiting_room}
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Visitors at the same time"
        type="number"
        min="1"
        required
        bind:value={settings.waiting_room.max_visitors}
      />
      <Amount
        label="Give up a place after"
        hint="Without any request from that visitor."
        kind="time"
        bind:value={settings.waiting_room.session_seconds}
      />
    </div>
  {/if}
</Section>

<Section
  icon={Repeat}
  title="One-time requests"
  about="A request works only once, so someone who copies it cannot send it again. For payments and similar forms. Start in Detect mode: pages that send many requests at once may be refused."
>
  {#snippet action()}
    <Switch bare label="One-time requests" checked={!!settings.anti_replay} onchange={replay} />
  {/snippet}
  {#if settings.anti_replay}
    <ModeChoice bind:value={settings.anti_replay.mode} />
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Page"
        hint="For example /pay."
        required
        bind:value={settings.anti_replay.path}
      />
      <Amount label="Valid for" kind="time" bind:value={settings.anti_replay.valid_seconds} />
    </div>
    <Methods bind:value={settings.anti_replay.methods} />
  {/if}
</Section>

<Section
  icon={Shuffle}
  title="Changing pages"
  about="Serves pages in a different form on every visit, which makes copying them harder. Search engines cannot read them either, so do not use it for pages that people should find."
>
  {#snippet action()}
    <Switch bare label="Changing pages" checked={!!settings.dynamic} onchange={dynamic} />
  {/snippet}
  {#if settings.dynamic}
    <Field
      label="Page"
      hint="/* means every page."
      required
      class="max-w-md"
      bind:value={settings.dynamic.path}
    />
    <Switch label="Change the HTML" bind:checked={settings.dynamic.html} />
    <Switch
      label="Change the JavaScript"
      hint="Only for classic scripts. Module scripts stop working."
      bind:checked={settings.dynamic.js}
    />
  {/if}
</Section>

<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W11 -->
<script lang="ts">
  import { modeNames, type Extras, type Mode, type Settings } from '$lib/apps';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';

  type Props = { settings: Settings; extras: Extras };
  let { settings = $bindable(), extras = $bindable() }: Props = $props();
  const modes = Object.entries(modeNames) as [Mode, string][];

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

{#snippet mode(value: Mode, set: (mode: Mode) => void)}
  <Field label="Mode">
    {#snippet control(id)}
      <select {id} class="field" bind:value={() => value, set}>
        {#each modes as [option, label] (option)}<option value={option}>{label}</option>{/each}
      </select>
    {/snippet}
  </Field>
{/snippet}

<div class="grid items-start gap-4 lg:grid-cols-2">
  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Challenge</h2>
    <Check
      label="Proof of work"
      hint="The browser is asked to do a short calculation. Clients without JavaScript do not pass."
      checked={!!settings.challenge}
      onchange={challenge}
    />
    {#if settings.challenge}
      {@render mode(settings.challenge.mode, (value) => {
        if (settings.challenge) settings.challenge.mode = value;
      })}
      <Field label="When">
        {#snippet control(id)}
          {#if settings.challenge}
            <select {id} class="field" bind:value={settings.challenge.when}>
              <option value="suspicious">When suspicious</option>
              <option value="always">Always</option>
            </select>
          {/if}
        {/snippet}
      </Field>
      <Field label="Difficulty">
        {#snippet control(id)}
          {#if settings.challenge}
            <select {id} class="field" bind:value={settings.challenge.difficulty}>
              <option value="low">Light</option>
              <option value="medium">Medium</option>
              <option value="high">Heavy</option>
            </select>
          {/if}
        {/snippet}
      </Field>
      <Field label="Path" required bind:value={settings.challenge.path} />
      <Field
        label="Valid for (seconds)"
        type="number"
        min="1"
        bind:value={settings.challenge.valid_seconds}
      />
      <Check
        label="Use CAPTCHA"
        hint="If the provider cannot be reached, proof of work takes its place."
        checked={!!settings.challenge.captcha}
        onchange={captcha}
      />
      {#if settings.challenge.captcha}
        <Field label="Provider">
          {#snippet control(id)}
            {#if settings.challenge?.captcha}
              <select {id} class="field" bind:value={settings.challenge.captcha.provider}>
                <option value="turnstile">Turnstile</option>
                <option value="hcaptcha">hCaptcha</option>
                <option value="recaptcha">reCAPTCHA</option>
              </select>
            {/if}
          {/snippet}
        </Field>
        <Field label="Site key" required bind:value={settings.challenge.captcha.site_key} />
        <Field
          label="Secret key"
          type="password"
          autocomplete="off"
          hint={settings.challenge.captcha.secret_file
            ? 'Already saved. Fill in to replace it.'
            : 'Not set yet.'}
          bind:value={
            () => extras.secrets.captcha_secret ?? '',
            (value) => (extras.secrets.captcha_secret = value || null)
          }
        />
      {/if}
    {/if}
  </Card>

  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Behavior detection</h2>
    <Check
      label="Watch for scanning and error spikes"
      checked={!!settings.behavior}
      onchange={behavior}
    />
    {#if settings.behavior}
      {@render mode(settings.behavior.mode, (value) => {
        if (settings.behavior) settings.behavior.mode = value;
      })}
      <Field
        label="Maximum 404 responses"
        hint="0 means they are not counted."
        type="number"
        min="0"
        bind:value={settings.behavior.not_found}
      />
      <Field
        label="Maximum other error responses"
        type="number"
        min="0"
        bind:value={settings.behavior.errors}
      />
      <Field label="Within (seconds)" type="number" min="1" bind:value={settings.behavior.seconds} />
      <Field
        label="Held for (seconds)"
        type="number"
        min="1"
        bind:value={settings.behavior.block_seconds}
      />
      <Field label="Action">
        {#snippet control(id)}
          {#if settings.behavior}
            <select {id} class="field" bind:value={settings.behavior.action}>
              <option value="block">Refuse</option>
              <option value="challenge">Challenge</option>
            </select>
          {/if}
        {/snippet}
      </Field>
    {/if}
  </Card>

  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Waiting room</h2>
    <Check
      label="Limit active visitors"
      hint="Applies when the application is in Protect mode."
      checked={!!settings.waiting_room}
      onchange={room}
    />
    {#if settings.waiting_room}
      <Field
        label="Maximum active visitors"
        type="number"
        min="1"
        bind:value={settings.waiting_room.max_visitors}
      />
      <Field
        label="Free a slot after idle time (seconds)"
        type="number"
        min="1"
        bind:value={settings.waiting_room.session_seconds}
      />
    {/if}
  </Card>

  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Anti-replay</h2>
    <Check
      label="One-time tokens"
      hint="⚠ Try it in Detect mode first. Pages that send many requests at once may be rejected."
      checked={!!settings.anti_replay}
      onchange={replay}
    />
    {#if settings.anti_replay}
      {@render mode(settings.anti_replay.mode, (value) => {
        if (settings.anti_replay) settings.anti_replay.mode = value;
      })}
      <Field label="Path" required bind:value={settings.anti_replay.path} />
      <Lines label="Method" bind:value={settings.anti_replay.methods} />
      <Field
        label="Token lifetime (seconds)"
        type="number"
        min="1"
        bind:value={settings.anti_replay.valid_seconds}
      />
    {/if}
  </Card>

  <Card class="space-y-4">
    <h2 class="text-section-title font-semibold">Dynamic protection</h2>
    <Check
      label="Serve pages in a different form on every visit"
      hint="Makes scraping harder. Search engines will not be able to read the pages either."
      checked={!!settings.dynamic}
      onchange={dynamic}
    />
    {#if settings.dynamic}
      <Field label="Path" required bind:value={settings.dynamic.path} />
      <Check label="HTML" bind:checked={settings.dynamic.html} />
      <Check
        label="JavaScript"
        hint="For classic scripts only. Module scripts will break."
        bind:checked={settings.dynamic.js}
      />
    {/if}
  </Card>
</div>

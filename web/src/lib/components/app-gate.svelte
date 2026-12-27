<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Who may reach the application at all (AB-07, AB-08). -->
<script lang="ts">
  import type { Extras, Settings } from '$lib/apps';
  import Card from '$lib/components/ui/card.svelte';
  import Check from '$lib/components/ui/check.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Lines from '$lib/components/ui/lines.svelte';

  type Props = { settings: Settings; extras: Extras };
  let { settings = $bindable(), extras = $bindable() }: Props = $props();

  const gate = (on: boolean) =>
    (settings.gate = on
      ? {
          kind: 'password',
          path: '/*',
          session_seconds: 28800,
          password_hash: null,
          issuer: null,
          client_id: null,
          secret_file: null,
          emails: [],
          email_domains: [],
          ldap_url: null,
          bind_dn: null,
        }
      : null);

  type Text = 'issuer' | 'client_id' | 'ldap_url' | 'bind_dn';
  const text = (key: Text) => ({
    get: () => settings.gate?.[key] ?? '',
    set: (value: string) => {
      if (settings.gate) settings.gate[key] = value || null;
    },
  });
  const issuer = text('issuer');
  const client = text('client_id');
  const url = text('ldap_url');
  const dn = text('bind_dn');
</script>

<Card class="max-w-2xl space-y-4">
  <h2 class="text-section-title font-semibold">Access gate</h2>
  <Check
    label="Require visitors to sign in first"
    hint="Stays on even when protection is turned off."
    checked={!!settings.gate}
    onchange={gate}
  />
  {#if settings.gate}
    <Field label="Sign-in method">
      {#snippet control(id)}
        {#if settings.gate}
          <select {id} class="field" bind:value={settings.gate.kind}>
            <option value="password">Shared password</option>
            <option value="oidc">OIDC</option>
            <option value="ldap">LDAP</option>
          </select>
        {/if}
      {/snippet}
    </Field>
    <Field label="Path" required bind:value={settings.gate.path} />
    <Field
      label="Session lifetime (seconds)"
      type="number"
      min="1"
      bind:value={settings.gate.session_seconds}
    />
    {#if settings.gate.kind === 'password'}
      <Field
        label="Password"
        type="password"
        autocomplete="new-password"
        minlength={8}
        hint={settings.gate.password_hash
          ? 'Already set. Fill in to replace it; people who are signed in must sign in again.'
          : 'At least 8 characters.'}
        bind:value={
          () => extras.secrets.gate_password ?? '',
          (value) => (extras.secrets.gate_password = value || null)
        }
      />
    {:else if settings.gate.kind === 'oidc'}
      <Field label="Issuer" hint="https://..." required bind:value={issuer.get, issuer.set} />
      <Field label="Client ID" required bind:value={client.get, client.set} />
      <Field
        label="Client secret"
        type="password"
        autocomplete="off"
        hint={settings.gate.secret_file ? 'Already saved. Fill in to replace it.' : 'Not set yet.'}
        bind:value={
          () => extras.secrets.gate_secret ?? '',
          (value) => (extras.secrets.gate_secret = value || null)
        }
      />
      <p class="text-muted-foreground">
        Register this redirect URL with the provider: https://your-app-domain/.rakitra-waf/oidc
      </p>
      <Lines label="Allowed email addresses" bind:value={settings.gate.emails} />
      <Lines
        label="Allowed email domains"
        hint="Leave both empty to allow every account at the provider. One per line."
        bind:value={settings.gate.email_domains}
      />
    {:else}
      <Field
        label="LDAP address"
        hint="ldaps://server:636"
        required
        bind:value={url.get, url.set}
      />
      <Field
        label="Bind DN"
        hint={'E.g. uid={username},ou=people,dc=example,dc=com'}
        required
        bind:value={dn.get, dn.set}
      />
    {/if}
  {/if}
</Card>

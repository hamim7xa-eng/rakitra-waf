<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Who may reach the application at all (AB-07, AB-08). -->
<script lang="ts">
  import Building from '@lucide/svelte/icons/network';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import LogIn from '@lucide/svelte/icons/log-in';
  import Users from '@lucide/svelte/icons/users';
  import type { Extras, Settings } from '$lib/apps';
  import Amount from '$lib/components/ui/amount.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Option from '$lib/components/ui/option.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Switch from '$lib/components/ui/switch.svelte';
  import Tags from '$lib/components/ui/tags.svelte';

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

  const kinds = [
    {
      value: 'password' as const,
      icon: KeyRound,
      title: 'Shared password',
      text: 'One password for everyone. The quickest way to hide a test site.',
    },
    {
      value: 'oidc' as const,
      icon: Users,
      title: 'Company account (OIDC)',
      text: 'People use an account they already have, for example at Google, Microsoft, or Keycloak.',
    },
    {
      value: 'ldap' as const,
      icon: Building,
      title: 'Company directory (LDAP)',
      text: 'People use their name and password from your own directory server.',
    },
  ];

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

<Section
  icon={LogIn}
  title="Sign-in gate"
  about="Puts a sign-in page in front of your application. Nobody reaches it without signing in, not even to see its login page. For test sites, admin panels, and internal tools."
>
  {#snippet action()}
    <Switch bare label="Sign-in gate" checked={!!settings.gate} onchange={gate} />
  {/snippet}
  {#if settings.gate}
    <p class="text-muted-foreground">Stays on even when protection is turned off.</p>
    <fieldset>
      <legend class="mb-2 font-semibold">How people sign in</legend>
      <div class="grid gap-3">
        {#each kinds as { value, icon, title, text } (value)}
          <Option
            {icon}
            {title}
            {text}
            name="gate"
            checked={settings.gate.kind === value}
            onselect={() => {
              if (settings.gate) settings.gate.kind = value;
            }}
          />
        {/each}
      </div>
    </fieldset>
    {#if settings.gate.kind === 'password'}
      <Field
        label="Password"
        type="password"
        autocomplete="new-password"
        minlength={8}
        class="max-w-md"
        hint={settings.gate.password_hash
          ? 'Already set. Fill in to replace it. Everyone then has to sign in again.'
          : 'At least 8 characters.'}
        bind:value={
          () => extras.secrets.gate_password ?? '',
          (value) => (extras.secrets.gate_password = value || null)
        }
      />
    {:else if settings.gate.kind === 'oidc'}
      <p class="rounded-control bg-background p-4">
        Register Rakitra WAF at your provider first, with this redirect address:
        <span class="mt-1 block font-mono text-xs/5 wrap-anywhere">
          https://{settings.domains[0] ?? 'your-domain'}/.rakitra-waf/oidc
        </span>
      </p>
      <Field
        label="Address of the provider (issuer)"
        placeholder="https://accounts.google.com"
        required
        bind:value={issuer.get, issuer.set}
      />
      <div class="grid gap-4 sm:grid-cols-2">
        <Field label="Client ID" required bind:value={client.get, client.set} />
        <Field
          label="Client secret"
          type="password"
          autocomplete="off"
          hint={settings.gate.secret_file
            ? 'Already saved. Fill in to replace it.'
            : 'Stored on the server and never shown again.'}
          bind:value={
            () => extras.secrets.gate_secret ?? '',
            (value) => (extras.secrets.gate_secret = value || null)
          }
        />
      </div>
      <Tags
        label="Who may enter: email addresses"
        placeholder="ana@example.com"
        bind:value={settings.gate.emails}
      />
      <Tags
        label="Who may enter: everyone with an address at"
        hint="Leave both lists empty to let in every account at the provider. With a public provider such as Google, that is anyone."
        placeholder="example.com"
        bind:value={settings.gate.email_domains}
      />
    {:else}
      <Field
        label="Address of the directory server"
        placeholder="ldaps://ldap.example.com:636"
        required
        bind:value={url.get, url.set}
      />
      <Field
        label="Name to sign in with (bind DN)"
        hint={'{username} is replaced by what the person types. For example uid={username},ou=people,dc=example,dc=com'}
        required
        bind:value={dn.get, dn.set}
      />
    {/if}
    <div class="grid gap-4 sm:grid-cols-2">
      <Field
        label="Page"
        hint="/* protects everything. /admin/* only that part."
        required
        bind:value={settings.gate.path}
      />
      <Amount label="Stay signed in for" kind="time" bind:value={settings.gate.session_seconds} />
    </div>
  {/if}
</Section>

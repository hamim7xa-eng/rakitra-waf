<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A large field with an icon. Passwords get a button that shows them. -->
<script lang="ts">
  import type { Component } from 'svelte';
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Field from '$lib/components/ui/field.svelte';
  import { cn } from '$lib/utils';
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import { t } from '$lib/i18n';

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    label: string;
    hint?: string;
    icon: Component<{ class?: string }>;
    value: string;
    /** Share it between two password fields to show both at once. */
    shown?: boolean;
  };
  let {
    label,
    hint,
    icon: Icon,
    value = $bindable(),
    shown = $bindable(false),
    type = 'text',
    class: className,
    ...rest
  }: Props = $props();
  const secret = $derived(type === 'password');
</script>

<Field {label} {hint} class="space-y-2">
  {#snippet control(id)}
    <div class="relative">
      <Icon class="pointer-events-none absolute top-4 left-4 size-4 text-muted-foreground" />
      <!-- bind:value is not allowed when the type changes. -->
      <!-- text-base keeps iOS from zooming in on phones. -->
      <input
        {id}
        type={secret && shown ? 'text' : type}
        autocapitalize={secret ? 'off' : undefined}
        spellcheck={secret ? 'false' : undefined}
        aria-describedby={hint && `${id}-hint`}
        class={cn(
          'field h-12 pl-11 text-base transition-colors read-only:text-muted-foreground lg:text-sm',
          secret && 'pr-12',
          className,
        )}
        {value}
        oninput={(event) => (value = event.currentTarget.value)}
        {...rest}
      />
      {#if secret}
        <button
          type="button"
          class="absolute inset-y-0 right-0 grid w-12 place-items-center rounded-control text-muted-foreground"
          aria-label={t('Show password')}
          aria-pressed={shown}
          onclick={() => (shown = !shown)}
        >
          {#if shown}
            <EyeOff class="size-4" aria-hidden="true" />
          {:else}
            <Eye class="size-4" aria-hidden="true" />
          {/if}
        </button>
      {/if}
    </div>
  {/snippet}
</Field>

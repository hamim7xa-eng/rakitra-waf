<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W05: what an application is built with. Nobody has to know: it only adds a few rules. -->
<script lang="ts">
  import Search from '@lucide/svelte/icons/search';
  import ShieldCheck from '@lucide/svelte/icons/shield-check';
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import type { Snippet } from 'svelte';
  import type { Schemas } from '$lib/api/client';
  import { findTechnologies } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import Card from '$lib/components/ui/card.svelte';
  import { n, t } from '$lib/i18n';

  type Props = {
    options: Schemas['AppOptions'];
    /** An id, or nothing when it is not known. */
    value: string;
    /** What the application itself seems to say. */
    guess?: string | null;
    /** Offers to ask the application. */
    children?: Snippet;
  };
  let { options, value = $bindable(), guess, children }: Props = $props();
  const id = $props.id();
  let query = $state('');

  const named = (wanted?: string | null) =>
    options.technologies.find((item) => item.id === wanted);
  const chosen = $derived(named(value));
  const guessed = $derived(named(guess));
  const kind = $derived(
    options.profiles.find((item) => item.id === (chosen?.profile ?? 'general')),
  );
  const found = $derived(findTechnologies(options.technologies, query));
  const nothing = $derived(query.trim() !== '' && !found.length);
  /** What is chosen stays in sight. */
  const shown = $derived(
    query.trim() || !chosen || found.includes(chosen) ? found : [...found, chosen],
  );

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || !query.trim()) return;
    // It would go to the next step.
    event.preventDefault();
    value = found[0]?.id ?? '';
  }
</script>

{#snippet chip(wanted: string, title: string)}
  <label
    class="flex min-h-10 cursor-pointer items-center rounded-full border bg-card px-4 transition-colors hover:border-muted-foreground has-checked:border-brand has-checked:bg-brand/10 has-checked:font-semibold has-checked:text-brand has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-brand"
  >
    <input
      type="radio"
      class="sr-only"
      name="{id}-technology"
      value={wanted}
      checked={value === wanted}
      onchange={() => (value = wanted)}
    />
    {title}
  </label>
{/snippet}

{#if guessed && guessed.id !== value}
  <div class="flex flex-wrap items-center gap-3 rounded-card border border-brand bg-brand/5 p-4">
    <Sparkles class="size-5 shrink-0 text-brand" />
    <p class="min-w-0 flex-1 basis-60" role="status">
      <strong>{t('This looks like {title}.', { title: guessed.title })}</strong>
      <span class="text-muted-foreground">{t('Your application shows signs of it. Is that right?')}</span>
    </p>
    <Button
      onclick={() => {
        value = guessed.id;
        query = '';
      }}>{t('Use {title}', { title: guessed.title })}</Button
    >
  </div>
{/if}

<Card class="space-y-4">
  <div class="relative">
    <Search
      class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
    />
    <input
      type="search"
      class="field w-full pl-9"
      aria-label={t('Search technologies')}
      placeholder={t('Search, for example Laravel, Python, or React')}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      onkeydown={keydown}
      bind:value={query}
    />
  </div>
  <fieldset class="relative">
    <legend class="mb-2 text-muted-foreground">{nothing ? t('Nothing found') : query.trim() ? t('Found') : t('Often used')}</legend>
    <div class="flex flex-wrap gap-2">
      {#each shown as item (item.id)}{@render chip(item.id, item.title)}{/each}
      {@render chip('', t('Not listed, or I do not know'))}
    </div>
  </fieldset>
  <div role="status" class="empty:hidden">{#if nothing}<p class="text-muted-foreground">
        {t('“{name}” is not in the list, and that is fine. It gets the same full protection.', { name: query.trim() })}
        {chosen ? t('Choose “Not listed” and continue.') : t('You can simply continue.')}
      </p>{/if}</div>
  {@render children?.()}
</Card>

<Card class="flex items-start gap-3">
  <ShieldCheck class="mt-0.5 size-5 shrink-0 text-success" />
  <div class="min-w-0">
    <p class="font-semibold" role="status">
      {#if chosen && chosen.profile !== 'general'}
        {n(kind?.rules.length ?? 0, 'Full protection, plus 1 extra rule for {title}', 'Full protection, plus {count} extra rules for {title}', { title: kind?.title })}
      {:else if chosen}
        {t('Full protection. {title} needs no special rules', { title: chosen.title })}
      {:else}
        {t('Full protection, whatever it is built with')}
      {/if}
    </p>
    <p class="mt-1 text-muted-foreground">
      {t('SQL injection, XSS, bots, and other attacks are handled the same for every application. It also watches for:')}
    </p>
    <ul class="mt-2 list-disc space-y-1 pl-5 text-muted-foreground">
      {#each kind?.rules ?? [] as rule (rule)}<li>{rule}</li>{/each}
    </ul>
    <p class="mt-2 text-muted-foreground">
      {t('A wrong choice does no harm. These rules only record at first, and you can change them later under Protection, Rules.')}
    </p>
  </div>
</Card>

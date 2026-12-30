<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- A short list of texts. Each becomes a tag after Enter, a comma, or leaving the field. -->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import Field from '$lib/components/ui/field.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    label: string;
    hint?: string;
    value: string[];
    required?: boolean;
    placeholder?: string;
    /** Repairs what someone typed or pasted. */
    clean?: (text: string) => string;
  };
  let { label, hint, value = $bindable(), required, placeholder, clean }: Props = $props();
  let text = $state('');
  let input = $state<HTMLInputElement>();

  function add(more: string) {
    const items = more
      .split(/[\s,]+/)
      .map((item) => (clean ? clean(item) : item))
      .filter(Boolean);
    if (items.length) value = [...new Set([...value, ...items])];
    text = '';
  }

  function press(event: KeyboardEvent) {
    if ((event.key === 'Enter' || event.key === ',') && text.trim()) {
      event.preventDefault();
      add(text);
    } else if (event.key === 'Backspace' && !text) {
      value = value.slice(0, -1);
    }
  }

  function paste(event: ClipboardEvent) {
    const pasted = event.clipboardData?.getData('text') ?? '';
    if (!/[\s,]/.test(pasted.trim())) return;
    event.preventDefault();
    add(`${text}${pasted}`);
  }

  function remove(item: string) {
    value = value.filter((other) => other !== item);
    input?.focus();
  }
</script>

<Field {label} {hint}>
  {#snippet control(id)}
    <div class="field flex flex-wrap items-center gap-1.5 px-2 py-1 has-[input:focus-visible]:outline-2 has-[input:focus-visible]:outline-offset-2 has-[input:focus-visible]:outline-brand">
      {#each value as item (item)}
        <span class="inline-flex max-w-full items-center rounded-md bg-border/60 pl-2 font-mono text-xs/7">
          <span class="truncate">{item}</span>
          <button
            type="button"
            class="grid size-7 shrink-0 place-items-center rounded-md hover:text-danger"
            aria-label={t('Remove {item}', { item })}
            onclick={() => remove(item)}><X class="size-3.5" aria-hidden="true" /></button
          >
        </span>
      {/each}
      <input
        bind:this={input}
        {id}
        class="h-7 min-w-32 flex-1 bg-transparent px-1 font-mono text-xs/5 outline-none"
        autocapitalize="off"
        autocomplete="off"
        spellcheck="false"
        required={required && value.length === 0}
        placeholder={value.length ? t('Add another') : placeholder}
        aria-describedby={hint && `${id}-hint`}
        bind:value={text}
        onkeydown={press}
        onpaste={paste}
        onblur={() => add(text)}
      />
    </div>
  {/snippet}
</Field>

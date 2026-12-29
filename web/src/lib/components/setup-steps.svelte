<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W01: where someone is in the setup. Only transform and opacity are animated. -->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import { t } from '$lib/i18n';

  type Props = { steps: { title: string; text: string }[]; current: number };
  let { steps, current }: Props = $props();
  const items = $derived(
    steps.map((step, index) => ({ ...step, done: index < current, active: index === current })),
  );
</script>

<ol>
  {#each items as { title, text, done, active }, index (title)}
    <li class="relative flex gap-5 pb-8 last:pb-0" aria-current={active ? 'step' : undefined}>
      {#if index < steps.length - 1}
        <span class="line bg-border"></span>
        <span class={['line fill bg-primary', done && 'full']}></span>
      {/if}
      <span class="relative grid size-10 shrink-0 place-items-center">
        {#if active}<span class="halo"></span>{/if}
        <span
          class={[
            'relative grid size-10 place-items-center rounded-full border font-semibold transition-colors duration-500',
            done || active
              ? 'border-primary bg-primary text-primary-foreground'
              : 'bg-background text-muted-foreground',
          ]}
        >
          {#if done}
            <Check class="size-5" aria-hidden="true" />
            <span class="sr-only">{t('Done:')}</span>
          {:else}
            {index + 1}
          {/if}
        </span>
      </span>
      <div class={['transition-opacity duration-500', !done && !active && 'opacity-70']}>
        <p class="text-base/6 font-semibold">{title}</p>
        <p class="text-muted-foreground">{text}</p>
      </div>
    </li>
  {/each}
</ol>

<style>
  .line {
    position: absolute;
    top: 40px;
    bottom: 0;
    left: 19px;
    width: 2px;
  }
  .fill {
    transform: scaleY(0);
    transform-origin: top;
    transition: transform 0.6s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .full {
    transform: none;
  }
  .halo {
    position: absolute;
    inset: 0;
    border-radius: 999px;
    background: var(--primary);
    animation: halo 2.4s ease-out infinite;
  }
  @media (prefers-reduced-motion: reduce) {
    .fill {
      transition: none;
    }
    .halo {
      animation: none;
    }
  }
  @keyframes halo {
    from {
      opacity: 0.5;
    }
    70%,
    to {
      opacity: 0;
      transform: scale(1.7);
    }
  }
</style>

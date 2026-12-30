<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W02: requests meet the firewall. An illustration, not live data. -->
<!-- Only transform and opacity are animated, so the browser never repaints a frame. -->
<script lang="ts">
  import Ban from '@lucide/svelte/icons/ban';
  import Check from '@lucide/svelte/icons/check';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import ShieldCheck from '@lucide/svelte/icons/shield-check';
  import { t } from '$lib/i18n';

  // Two requests per lane, half a cycle apart, so they never overlap.
  // `start` is the part of the cycle that has already passed when the page opens.
  const requests = [
    { lane: 0, start: 0.7, request: 'GET /products' },
    { lane: 0, start: 0.2, request: "GET /?id=1' OR 1=1", attack: t('SQL injection') },
    { lane: 1, start: 0.45, request: 'GET /../etc/passwd', attack: t('Path traversal') },
    { lane: 1, start: 0.95, request: 'POST /checkout' },
    { lane: 2, start: 0.83, request: 'GET /blog/launch' },
    { lane: 2, start: 0.33, request: 'GET /?q=<script>', attack: t('Cross-site script') },
    { lane: 3, start: 0.58, request: 'POST /api/orders' },
    { lane: 3, start: 0.08, request: 'GET /pricing' },
  ];

  const key = 'login-traffic-paused';
  const saved = () => {
    try {
      return localStorage.getItem(key) === 'yes';
    } catch {
      return false;
    }
  };
  let paused = $state(saved());

  function toggle() {
    paused = !paused;
    try {
      if (paused) localStorage.setItem(key, 'yes');
      else localStorage.removeItem(key);
    } catch {
      // Storage may be blocked; the choice then lasts until a reload.
    }
  }
</script>

<figure class={{ paused }}>
  <div class="scene" aria-hidden="true">
    <span class="glow"></span>
    <span class="gate"></span>
    {#each requests as { lane, start, request, attack } (request)}
      <span
        class={['request', attack ? 'attack' : 'visitor']}
        style:--lane={lane}
        style:--start={start}
      >
        <span class="face"><span class="dot"></span>{request}</span>
        <span class="face verdict">
          {#if attack}<Ban class="size-3.5" />{:else}<Check class="size-3.5" />{/if}
          {attack ?? request}
        </span>
      </span>
    {/each}
    <span class="label left-10">{t('Internet')}</span>
    <span class="shield"><ShieldCheck class="size-7" /></span>
    <span class="label right-10">{t('Your app')}</span>
  </div>
  <figcaption class="mt-3 flex items-center justify-between px-10 text-xs/4 text-muted-foreground">
    {t('Example traffic')}
    <button
      type="button"
      class="-mr-3 inline-flex min-h-8 items-center gap-2 rounded-control px-3 font-semibold transition-colors hover:text-foreground"
      onclick={toggle}
    >
      {#if paused}
        <Play class="size-3" aria-hidden="true" /> {t('Play animation')}
      {:else}
        <Pause class="size-3" aria-hidden="true" /> {t('Pause animation')}
      {/if}
    </button>
  </figcaption>
</figure>

<style>
  .scene {
    --cycle: 14s;
    position: relative;
    height: 264px;
    overflow: hidden;
    contain: strict;
    container-type: inline-size;
  }
  .glow {
    position: absolute;
    inset: 0 calc(50% - 220px);
    background: radial-gradient(closest-side, #ff910038, transparent);
    animation: breathe 5s ease-in-out infinite alternate;
  }
  .gate {
    position: absolute;
    inset: 0 calc(50% - 1px);
    background: linear-gradient(transparent, #ff9100 25% 75%, transparent);
  }
  .shield {
    position: absolute;
    top: 104px;
    left: calc(50% - 28px);
    display: grid;
    width: 56px;
    height: 56px;
    place-items: center;
    border-radius: var(--radius-panel);
    background: var(--primary);
    color: var(--primary-foreground);
    box-shadow: 0 0 0 6px var(--background);
  }
  .label {
    position: absolute;
    top: 124px;
    font: 600 12px/16px var(--font-sans);
    color: var(--muted-foreground);
  }

  /* The shield sits between lanes 1 and 2. */
  .request {
    position: absolute;
    top: calc(var(--lane) * 44px + 6px + round(down, var(--lane) / 2, 1) * 76px);
    left: 0;
    display: grid;
    opacity: 0;
    font: 12px/16px var(--font-mono);
    white-space: nowrap;
    animation: var(--cycle) linear calc(var(--start) * var(--cycle) * -1) infinite;
  }
  .visitor {
    --color: var(--success);
    animation-name: pass;
  }
  .attack {
    --color: var(--danger);
    animation-name: stop;
  }
  .face {
    display: flex;
    grid-area: 1 / 1;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card);
  }
  .dot {
    width: 6px;
    height: 6px;
    margin: 0 4px;
    border-radius: 999px;
    background: var(--muted-foreground);
  }
  .verdict {
    border-color: var(--color);
    background: color-mix(in srgb, var(--color) 14%, var(--card));
    color: var(--color);
    opacity: 0;
    animation: inherit;
    animation-name: reveal;
  }
  .attack .verdict {
    animation-name: reveal-attack;
  }

  .paused * {
    animation-play-state: paused;
  }
  @media (prefers-reduced-motion: reduce) {
    .glow {
      animation: none;
    }
  }

  /* The middle of a request crosses the gate at exactly half of the cycle. */
  @keyframes pass {
    0% {
      opacity: 0;
      transform: translateX(-100%);
    }
    8%,
    92% {
      opacity: 1;
    }
    100% {
      opacity: 0;
      transform: translateX(100cqw);
    }
  }
  /* An attack slows down at the gate, shows what it was, and fades. */
  @keyframes stop {
    0% {
      opacity: 0;
      transform: translateX(-100%);
      animation-timing-function: cubic-bezier(0.3, 0.3, 0.5, 1);
    }
    8% {
      opacity: 1;
    }
    40% {
      transform: translateX(calc(50cqw - 100% - 10px));
    }
    56% {
      opacity: 1;
      transform: translateX(calc(50cqw - 100% - 10px));
      animation-timing-function: ease-in;
    }
    62%,
    100% {
      opacity: 0;
      transform: translateX(calc(50cqw - 100% - 26px));
    }
  }
  @keyframes reveal {
    0%,
    48% {
      opacity: 0;
    }
    51%,
    100% {
      opacity: 1;
    }
  }
  @keyframes reveal-attack {
    0%,
    37% {
      opacity: 0;
    }
    40%,
    100% {
      opacity: 1;
    }
  }
  @keyframes breathe {
    from {
      opacity: 0.6;
    }
  }
</style>

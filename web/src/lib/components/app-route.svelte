<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The way of a request: visitor, Rakitra WAF, application. -->
<script lang="ts">
  import AppWindow from '@lucide/svelte/icons/app-window';
  import Shield from '@lucide/svelte/icons/shield';
  import Users from '@lucide/svelte/icons/users';

  type Props = {
    domains: string[];
    upstreams: string[];
    https: boolean;
    mode: string;
    /** The other proxy is named when there is one. */
    behind?: boolean;
  };
  let { domains, upstreams, https, mode, behind = false }: Props = $props();
  const does: Record<string, string> = {
    block: 'Blocks attacks',
    detect: 'Records attacks, blocks nothing',
    off: 'Passes everything on',
  };
  const stops = $derived([
    {
      icon: Users,
      title: 'Visitor',
      text: domains.map((name) => `${https ? 'https' : 'http'}://${name}`).join(', ') || 'Your domain',
    },
    { icon: Shield, title: 'Rakitra WAF', text: does[mode] ?? mode },
    {
      icon: AppWindow,
      title: 'Your application',
      text: upstreams.filter(Boolean).join(', ') || 'Its address',
    },
  ]);
</script>

<ol>
  {#each stops as { icon: Icon, title, text }, index (title)}
    <li class="relative flex gap-3 pb-6 last:pb-0">
      {#if index < stops.length - 1}
        <span class="line"><span class={['dot', index && 'later']}></span></span>
      {/if}
      <span
        class={[
          'relative grid size-10 shrink-0 place-items-center rounded-full border',
          index === 1 ? 'border-primary bg-primary text-primary-foreground' : 'bg-background',
        ]}
      >
        <Icon class="size-5" aria-hidden="true" />
      </span>
      <div class="min-w-0">
        <p class="font-semibold">{title}</p>
        <p class="wrap-anywhere text-muted-foreground">{text}</p>
        {#if index === 0 && behind}<p class="text-muted-foreground">Through your CDN or proxy</p>{/if}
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
    overflow: hidden;
    background: var(--border);
  }
  .dot {
    position: absolute;
    inset: 0;
    background: linear-gradient(transparent, var(--primary));
    transform: translateY(-100%);
    animation: travel 2.4s linear infinite;
  }
  .later {
    animation-delay: 1.2s;
  }
  @media (prefers-reduced-motion: reduce) {
    .dot {
      animation: none;
    }
  }
  @keyframes travel {
    50%,
    to {
      transform: translateY(100%);
    }
  }
</style>

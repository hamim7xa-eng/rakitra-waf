<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The parts of an application: beside the page, or above it on smaller screens. -->
<script lang="ts">
  import Ban from '@lucide/svelte/icons/ban';
  import Bot from '@lucide/svelte/icons/bot';
  import Braces from '@lucide/svelte/icons/braces';
  import Cable from '@lucide/svelte/icons/cable';
  import Gauge from '@lucide/svelte/icons/gauge';
  import House from '@lucide/svelte/icons/house';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import Lock from '@lucide/svelte/icons/lock';
  import ScanEye from '@lucide/svelte/icons/scan-eye';
  import { router } from '$lib/router.svelte';
  import { t } from '$lib/i18n';

  type Props = {
    base: string;
    tab: string;
    /** The settings too. */
    all: boolean;
  };
  let { base, tab, all }: Props = $props();
  const overview = { label: '', items: [{ path: '', label: t('Overview'), icon: House }] };
  const settings = [
    {
      label: t('Setup'),
      items: [
        { path: 'proxy', label: t('Connection'), icon: Cable },
        { path: 'tls', label: 'HTTPS', icon: Lock },
      ],
    },
    {
      label: t('Protection'),
      items: [
        { path: 'detection', label: t('Detection'), icon: ScanEye },
        { path: 'limits', label: t('Limits and logins'), icon: Gauge },
        { path: 'bot', label: t('Bots'), icon: Bot },
        { path: 'api', label: t('API protection'), icon: Braces },
      ],
    },
    {
      label: t('Visitors'),
      items: [
        { path: 'access', label: t('Sign-in gate'), icon: KeyRound },
        { path: 'blocking', label: t('Block page'), icon: Ban },
      ],
    },
  ];
  const groups = $derived(all ? [overview, ...settings] : [overview]);
  const reveal = (link: HTMLElement) =>
    link.scrollIntoView?.({ block: 'nearest', inline: 'center' });
</script>

<nav
  aria-label={t('Application sections')}
  class="min-w-0 overflow-x-auto max-xl:relative max-xl:border-b xl:sticky xl:top-4"
>
  <div class="flex gap-1 xl:flex-col xl:gap-5">
    {#each groups as { label, items } (label)}
      <div class="shrink-0">
        {#if label}
          <p class="mb-1 px-3 text-xs/4 font-semibold text-muted-foreground max-xl:sr-only">{label}</p>
        {/if}
        <ul class="flex gap-1 xl:flex-col">
          {#each items as { path, label, icon: Icon } (path)}
            <li>
              <a
                href={path ? `${base}/${path}` : base}
                onclick={router.follow}
                aria-current={tab === path ? 'page' : undefined}
                {@attach tab === path && reveal}
                class={[
                  'flex min-h-10 items-center gap-2.5 px-3 whitespace-nowrap hover:text-brand max-xl:border-b-2 xl:rounded-control',
                  tab === path
                    ? 'font-semibold text-brand max-xl:border-brand xl:bg-brand/10'
                    : 'max-xl:border-transparent',
                ]}
              >
                <Icon class="size-4 shrink-0" aria-hidden="true" />
                {label}
              </a>
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </div>
</nav>

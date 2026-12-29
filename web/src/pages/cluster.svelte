<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W29. Read only: nodes are added with `rakitra-waf cluster add-node`. -->
<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';
  import Server from '@lucide/svelte/icons/server';
  import { api, ask, type Schemas } from '$lib/api/client';
  import Snippet from '$lib/components/snippet.svelte';
  import Steps from '$lib/components/steps.svelte';
  import Verdict from '$lib/components/verdict.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { formatAway, formatExact } from '$lib/format';
  import { Resource } from '$lib/resource.svelte';
  import { n, t } from '$lib/i18n';
  import { said } from '$lib/server-text';

  type Node = Schemas['NodeStatus'];
  const cluster = new Resource(() => ask(api.GET('/api/v1/cluster')));
  $effect(() => {
    const timer = setInterval(cluster.refresh, 10_000);
    return () => clearInterval(timer);
  });

  function look(node: Node) {
    if (node.problem) return { text: t('Has a problem'), symbol: '✕', color: 'text-danger' };
    if (!node.seen) return { text: t('Not connected yet'), symbol: '○', color: 'text-muted-foreground' };
    if (!node.current) return { text: t('Uses older settings'), symbol: '◐', color: 'text-warning' };
    return { text: t('Up to date'), symbol: '●', color: 'text-success' };
  }

  function verdict(data: Schemas['ClusterStatus']) {
    if (data.problem) {
      return { look: 'warning' as const, title: t('The servers are not in step'), text: said(data.problem) };
    }
    if (data.role === 'node') {
      return {
        look: data.synced ? ('good' as const) : ('warning' as const),
        title: data.synced
          ? t('This server follows the main server')
          : t('This server has not reached the main server yet'),
        text: t('Change settings on the main server. They arrive here by themselves. When the main server is away, this one keeps protecting with its last settings.'),
      };
    }
    const behind = (data.nodes ?? []).filter((node) => !node.current || node.problem).length;
    const total = data.nodes?.length ?? 0;
    if (behind) {
      return {
        look: 'warning' as const,
        title: t('{behind} of {total} servers need attention', { behind, total }),
        text: t('They keep protecting with their last settings.'),
      };
    }
    return total
      ? {
          look: 'good' as const,
          title: n(total, 'The other server is up to date', 'All {count} servers are up to date'),
          text: t('This is the main server. What you change here is sent to the others.'),
        }
      : {
          look: 'neutral' as const,
          title: t('This is the main server, without others yet'),
          text: t('Add the first one with the command below.'),
        };
  }
  const HOST = 'rakitra-waf cluster init --host waf-main.internal';
  const ADD = 'rakitra-waf cluster add-node web1';
</script>

<Title
  text={t('Servers')}
  about={t('Use several servers together: you change settings on one, and all of them protect your visitors.')}
/>
<Load resource={cluster}>
  {#snippet children(data)}
    <div class="space-y-4">
      {#if !data.role}
        <Verdict
          look="good"
          title={t('This server works on its own')}
          text={t('That is all most websites need. More servers help when one cannot handle all visitors, or when the site must stay up while a server is down.')}
        />
        <Section
          icon={Plus}
          title={t('Do you need more servers?')}
          about={t('This is set up on the servers themselves, not in this panel.')}
        >
          <div class="-mb-1">
            <Steps
              steps={[
                [t('Prepare this server'), t('It becomes the main server, where you change settings.')],
                [t('Add another server'), t('The command makes the files that let it connect. Copy them there.')],
                [t('Tell both their role'), t('Fill in “cluster” in the configuration of each server, and restart it.')],
              ]}
            />
          </div>
          <Snippet text={`${HOST}\n${ADD}`} />
          <p class="text-muted-foreground">
            {t('Several servers also need a PostgreSQL database for events. The user guide explains it in “Several servers”.')}
          </p>
        </Section>
      {:else}
        <Verdict {...verdict(data)}>
          <dl class="grid gap-4 sm:grid-cols-3">
            <div>
              <dt class="text-muted-foreground">{t('Settings in use')}</dt>
              <dd class="font-mono text-[13px]/6">{data.revision?.slice(0, 12) || t('None yet')}</dd>
            </div>
            {#if data.controller}
              <div>
                <dt class="text-muted-foreground">{t('Main server')}</dt>
                <dd class="font-semibold wrap-anywhere">{data.controller}</dd>
              </div>
              <div>
                <dt class="text-muted-foreground">{t('Last contact')}</dt>
                <dd class="font-semibold" title={data.synced ? formatExact(data.synced) : undefined}>
                  {data.synced ? formatAway(data.synced) : t('Never')}
                </dd>
              </div>
            {/if}
          </dl>
        </Verdict>
        {#if data.role === 'controller'}
          {#if data.nodes?.length}
            <ul class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3" aria-label={t('Other servers')}>
              {#each data.nodes as node (node.name)}
                {const { text, symbol, color } = $derived(look(node))}
                <li class="rounded-card border bg-card p-5">
                  <p class="flex items-center gap-3">
                    <Server class="size-5 shrink-0 text-muted-foreground" aria-hidden="true" />
                    <strong class="min-w-0 flex-1 text-base/6 wrap-anywhere">{node.name}</strong>
                  </p>
                  <p class={['mt-3 font-semibold', color]}>
                    <span aria-hidden="true">{symbol}</span>
                    {text}
                  </p>
                  {#if node.problem}<p class="wrap-anywhere">{said(node.problem)}</p>{/if}
                  <p
                    class="text-muted-foreground"
                    title={node.seen ? formatExact(node.seen) : undefined}
                  >
                    {node.seen ? t('Last contact {seen}', { seen: formatAway(node.seen) }) : t('No contact since this server started')}
                    {node.version ? t('· version {version}', { version: node.version }) : ''}
                  </p>
                </li>
              {/each}
            </ul>
          {/if}
          <Section
            icon={Plus}
            title={t('Add a server')}
            about={t('Run this here, copy the files it makes to the new server, and add its name to “cluster.nodes” in the configuration.')}
          >
            <Snippet text={ADD} />
          </Section>
        {/if}
      {/if}
    </div>
  {/snippet}
</Load>

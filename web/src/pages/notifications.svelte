<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W34 -->
<script lang="ts">
  import { api, ask } from '$lib/api/client';
  import NotificationForm from '$lib/components/notification-form.svelte';
  import SyslogForm from '$lib/components/syslog-form.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Title from '$lib/components/ui/title.svelte';
  import { Resource } from '$lib/resource.svelte';

  const integrations = new Resource(() => ask(api.GET('/api/v1/integrations')));

  $effect(() => {
    const timer = setInterval(integrations.refresh, 10_000);
    return () => clearInterval(timer);
  });
</script>

<Title
  text="Notifications and SIEM"
  about="Messages to Telegram, Discord, or a webhook, and events to a syslog server."
/>
<Load resource={integrations}>
  {#snippet children({ notifications, syslog })}
    <div class="space-y-6">
      <NotificationForm {notifications} refresh={integrations.refresh} />
      <SyslogForm {syslog} refresh={integrations.refresh} />
    </div>
  {/snippet}
</Load>

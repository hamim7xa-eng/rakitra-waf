<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
  import Braces from '@lucide/svelte/icons/braces';
  import CodeXml from '@lucide/svelte/icons/code-xml';
  import Database from '@lucide/svelte/icons/database';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import FolderLock from '@lucide/svelte/icons/folder-lock';
  import KeyRound from '@lucide/svelte/icons/key-round';
  import ListFilter from '@lucide/svelte/icons/list-filter';
  import Network from '@lucide/svelte/icons/network';
  import Shield from '@lucide/svelte/icons/shield';
  import Terminal from '@lucide/svelte/icons/terminal';
  import Upload from '@lucide/svelte/icons/upload';
  import type { Schemas } from '$lib/api/client';

  let { detector }: { detector?: Schemas['DetectorName'] | null } = $props();
  const icons: Partial<Record<Schemas['DetectorName'], typeof Shield>> = {
    command_injection: Terminal,
    data_leak: KeyRound,
    error_leak: TriangleAlert,
    malformed_body: TriangleAlert,
    path_traversal: FolderLock,
    sql_injection: Database,
    ssrf: Network,
    upload: Upload,
    webshell: Terminal,
    xpath_injection: Braces,
    xss: CodeXml,
    xxe: Braces,
  };
  const Icon = $derived(detector ? (icons[detector] ?? Shield) : ListFilter);
</script>

<span class="grid size-10 shrink-0 place-items-center rounded-control bg-brand/10 text-brand">
  <Icon class="size-5" />
</span>

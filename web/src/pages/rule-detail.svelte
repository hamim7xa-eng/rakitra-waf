<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W19. The names of new ones cannot be ids. -->
<script lang="ts">
  import RuleView from '$lib/components/rule-view.svelte';
  import { router } from '$lib/router.svelte';

  const id = $derived(decodeURIComponent(router.path.split('/')[3] ?? ''));
</script>

{#key id}
  {#if id === '_new'}<RuleView />
  {:else if id === '_tambalan'}<RuleView patch />
  {:else}<RuleView {id} />{/if}
{/key}

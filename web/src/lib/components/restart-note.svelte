<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- The panel cannot restart the service that shows it. -->
<script lang="ts">
  import Snippet from '$lib/components/snippet.svelte';
</script>

<div>
  <p class="mb-2">Run this on the server. Visitors may notice a short pause.</p>
  <Snippet text="sudo systemctl restart rakitra-waf" />
</div>

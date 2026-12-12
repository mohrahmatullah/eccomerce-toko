<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import SellerShell from '#lib/components/shell/SellerShell.svelte';

	let { children }: { children: Snippet } = $props();
</script>

<SellerShell pathname={page.url.pathname}>
	{@render children()}
</SellerShell>

<script lang="ts">
	import '../app.css';
	import favicon from '#lib/assets/favicon.svg';
	import { onMount } from 'svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// PWA /seller: shell di cache service worker (hanya build produksi).
	onMount(() => {
		if (import.meta.env.PROD && 'serviceWorker' in navigator)
			void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{@render children()}

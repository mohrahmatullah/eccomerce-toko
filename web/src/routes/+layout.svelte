<script lang="ts">
	import '../app.css';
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
	<link rel="icon" type="image/svg+xml" href="/icons/mark.svg" />
	<meta name="theme-color" content="#047857" />
	<link rel="manifest" href="/manifest.webmanifest" />
</svelte:head>

{@render children()}

<script lang="ts">
	import { resolve } from '$app/paths';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';

	let { data } = $props();
</script>

<svelte:head><title>Pesanan · DariDanKe</title></svelte:head>

<main class="mx-auto flex min-h-screen w-full max-w-md flex-col justify-center gap-4 p-4">
	<h1 class="text-2xl font-semibold" data-testid="deep-link-title">
		{data.kind === 'not_found' ? 'Pesanan tidak ditemukan.' : 'Pesanan tidak dapat dibuka'}
	</h1>
	{#if data.kind === 'error'}<ErrorBanner message={data.message} testid="deep-link-error" />{/if}
	<a
		class="text-sm text-primary underline focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/(app)/dashboard')}
	>
		Ke dasbor penjual
	</a>
</main>

<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	let { children }: { children: Snippet } = $props();

	// Halaman data (grup `(app)`) memakai lebar penuh; login/MFA tetap kartu sempit.
	const wide = $derived(page.route.id?.includes('/(app)/') ?? false);
</script>

{#if wide}
	<!-- Cangkang (sidebar, topbar) disediakan (app)/+layout.svelte. -->
	{@render children()}
{:else}
	<div class="min-h-screen bg-surface-admin">
		<main
			class="mx-auto flex min-h-screen w-full flex-col gap-4 p-4 {wide
				? 'max-w-7xl md:p-6'
				: 'max-w-md justify-center'}"
		>
			{@render children()}
		</main>
	</div>
{/if}

<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import SkipLink from '#lib/components/shell/SkipLink.svelte';
	let { children }: { children: Snippet } = $props();

	// Halaman data (grup `(app)`) memakai AdminShell; login/MFA tetap kartu sempit.
	const shell = $derived(page.route.id?.includes('/(app)/') ?? false);
</script>

{#if shell}
	{@render children()}
{:else}
	<SkipLink />
	<div class="min-h-dvh bg-surface-admin">
		<main
			id="konten"
			tabindex="-1"
			class="mx-auto flex min-h-dvh w-full max-w-md flex-col justify-center gap-4 p-4 focus:outline-none"
		>
			{@render children()}
		</main>
	</div>
{/if}

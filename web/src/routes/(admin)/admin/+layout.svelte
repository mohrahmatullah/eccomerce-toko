<script lang="ts">
	import type { Snippet } from 'svelte';
	let { children }: { children: Snippet } = $props();
</script>

<div class="min-h-screen bg-surface-admin">
	<main class="mx-auto flex min-h-screen w-full max-w-md flex-col justify-center gap-4 p-4">
		{@render children()}
	</main>
</div>

<script lang="ts">
	import type { Snippet } from 'svelte';
	let { children }: { children: Snippet } = $props();
</script>

<main
	class="mx-auto flex min-h-screen w-full max-w-md flex-col justify-center gap-4 p-4 md:max-w-lg"
>
	{@render children()}
</main>

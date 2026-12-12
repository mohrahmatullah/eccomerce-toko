<script lang="ts">
	import type { Snippet } from 'svelte';
	import SkipLink from '#lib/components/shell/SkipLink.svelte';

	let { children }: { children: Snippet } = $props();
</script>

<SkipLink />
<main
	id="konten"
	tabindex="-1"
	class="mx-auto flex min-h-dvh w-full max-w-md flex-col justify-center gap-4 p-4 focus:outline-none md:max-w-lg"
>
	{@render children()}
</main>

<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		sub?: string;
		actions?: Snippet;
	}
	let { title, sub, actions }: Props = $props();
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<div class="min-w-0">
		<h1 class="text-2xl font-semibold tracking-tight [text-wrap:balance]">{title}</h1>
		{#if sub}<p class="text-sm text-muted">{sub}</p>{/if}
	</div>
	{#if actions}<div class="flex items-center gap-2">{@render actions()}</div>{/if}
</div>

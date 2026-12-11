<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		testid: string;
		onclose: () => void;
		children: Snippet;
	}
	let { title, testid, onclose, children }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="fixed inset-0 z-50 flex items-center justify-center bg-foreground/40 p-4">
	<div
		role="dialog"
		aria-modal="true"
		aria-labelledby="{testid}-title"
		data-testid={testid}
		class="flex w-full max-w-md flex-col gap-4 rounded-card border border-border-admin bg-surface p-4"
	>
		<h2 id="{testid}-title" class="text-lg font-semibold">{title}</h2>
		{@render children()}
	</div>
</div>

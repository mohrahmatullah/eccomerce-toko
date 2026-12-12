<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		message?: string;
		action?: Snippet;
		testid?: string;
	}
	let { title, message, action, testid = 'empty-state' }: Props = $props();
</script>

<div
	class="flex flex-col items-center gap-2 rounded-card bg-surface p-8 text-center shadow-card"
	data-testid={testid}
>
	<span class="grid size-11 place-items-center rounded-button bg-primary-tint text-primary">
		<svg
			viewBox="0 0 24 24"
			class="size-5 fill-none stroke-current"
			stroke-width="1.75"
			stroke-linecap="round"
			stroke-linejoin="round"
			aria-hidden="true"
		>
			<path d="M4 7h16M4 12h16M4 17h10" />
		</svg>
	</span>
	<p class="font-semibold">{title}</p>
	{#if message}<p class="text-sm text-muted">{message}</p>{/if}
	{#if action}<div class="mt-2">{@render action()}</div>{/if}
</div>

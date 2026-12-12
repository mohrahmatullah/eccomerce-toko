<script lang="ts">
	import Button from './Button.svelte';

	interface Props {
		message: string;
		onretry?: () => void;
		testid?: string;
	}
	let { message, onretry, testid = 'error-state' }: Props = $props();
</script>

<div
	role="alert"
	data-testid={testid}
	class="flex flex-wrap items-center gap-3 rounded-card bg-danger-soft p-3 text-danger"
>
	<p class="min-w-0 flex-1 text-sm font-medium">{message}</p>
	{#if onretry}
		<Button variant="secondary" onclick={onretry} data-testid="{testid}-retry">Coba lagi</Button>
	{/if}
</div>

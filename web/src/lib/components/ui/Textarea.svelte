<script lang="ts">
	import type { HTMLTextareaAttributes } from 'svelte/elements';

	interface Props extends HTMLTextareaAttributes {
		label: string;
		id: string;
		error?: string;
		value?: string;
	}
	let { label, id, error, value = $bindable(''), ...rest }: Props = $props();
</script>

<div class="flex flex-col gap-1">
	<label for={id} class="text-sm font-medium text-foreground">{label}</label>
	<textarea
		{id}
		bind:value
		class="min-h-24 rounded-button border bg-surface px-3 py-2 text-foreground hover:border-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 {error
			? 'border-danger'
			: 'border-border-admin'}"
		aria-invalid={error ? 'true' : undefined}
		{...rest}></textarea>
	{#if error}<p class="text-sm text-danger">{error}</p>{/if}
</div>

<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends HTMLInputAttributes {
		label: string;
		id: string;
		error?: string;
		value?: string;
	}
	let { label, id, error, value = $bindable(''), ...rest }: Props = $props();
</script>

<div class="flex flex-col gap-1">
	<label for={id} class="text-sm font-medium text-foreground">{label}</label>
	<input
		{id}
		bind:value
		class="min-h-button rounded-button border bg-surface px-3 text-foreground placeholder:text-muted hover:border-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 {error
			? 'border-danger'
			: 'border-border'}"
		aria-invalid={error ? 'true' : undefined}
		aria-describedby={error ? `${id}-error` : undefined}
		{...rest}
	/>
	{#if error}
		<p id="{id}-error" class="text-sm text-danger">{error}</p>
	{/if}
</div>

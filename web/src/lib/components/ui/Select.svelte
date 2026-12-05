<script lang="ts">
	import type { HTMLSelectAttributes } from 'svelte/elements';

	interface Props extends HTMLSelectAttributes {
		label: string;
		id: string;
		value?: string;
		options: Array<{ value: string; label: string }>;
	}
	let { label, id, value = $bindable(''), options, ...rest }: Props = $props();
</script>

<div class="flex flex-col gap-1">
	<label for={id} class="text-sm font-medium text-foreground">{label}</label>
	<select
		{id}
		bind:value
		class="min-h-button rounded-button border border-border-admin bg-surface px-3 text-foreground hover:border-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50"
		{...rest}
	>
		{#each options as o (o.value)}
			<option value={o.value}>{o.label}</option>
		{/each}
	</select>
</div>

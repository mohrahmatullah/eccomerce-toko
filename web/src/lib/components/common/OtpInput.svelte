<script lang="ts">
	import Input from '#lib/components/ui/Input.svelte';

	interface Props {
		id: string;
		label?: string;
		value?: string;
		error?: string;
		testid: string;
	}
	let { id, label = 'Kode verifikasi', value = $bindable(''), error, testid }: Props = $props();
</script>

<Input
	{id}
	{label}
	{error}
	bind:value
	inputmode="numeric"
	autocomplete="one-time-code"
	maxlength={8}
	data-testid={testid}
/>

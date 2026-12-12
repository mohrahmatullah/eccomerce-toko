<script lang="ts">
	import Button from '../ui/Button.svelte';
	import Input from '../ui/Input.svelte';

	interface Props {
		onsubmit: (pin: string) => void | Promise<void>;
		error?: string;
		disabled?: boolean;
		loading?: boolean;
	}
	let { onsubmit, error = '', disabled = false, loading = false }: Props = $props();
	let pin = $state('');
	const valid = $derived(/^\d{6}$/.test(pin));
	$effect(() => {
		const digits = pin.replace(/\D/g, '').slice(0, 6);
		if (digits !== pin) pin = digits;
	});
</script>

<form
	class="flex flex-col gap-3"
	onsubmit={(e) => {
		e.preventDefault();
		if (valid) void onsubmit(pin);
	}}
>
	<Input
		id="handover-pin"
		label="PIN serah-terima (6 digit)"
		inputmode="numeric"
		autocomplete="off"
		maxlength={6}
		{error}
		{disabled}
		bind:value={pin}
		data-testid="pin-input"
	/>
	<Button
		type="submit"
		variant="cta"
		disabled={!valid || disabled}
		{loading}
		data-testid="pin-submit"
	>
		Verifikasi PIN
	</Button>
</form>

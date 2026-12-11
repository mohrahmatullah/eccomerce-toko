<script lang="ts">
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import Modal from './Modal.svelte';

	interface Props {
		title: string;
		confirmLabel: string;
		/** Alasan wajib bila true (suspend, blacklist, blokir). */
		required?: boolean;
		danger?: boolean;
		error?: string;
		busy?: boolean;
		onconfirm: (reason: string) => void;
		oncancel: () => void;
	}
	let {
		title,
		confirmLabel,
		required = true,
		danger = false,
		error = '',
		busy = false,
		onconfirm,
		oncancel
	}: Props = $props();
	let reason = $state('');

	// Validasi alasan kosong sengaja diserahkan ke server (400 "Input tidak valid.") agar satu sumber kebenaran.
	function submit(e: SubmitEvent) {
		e.preventDefault();
		onconfirm(reason.trim());
	}
</script>

<Modal {title} testid="reason-dialog" onclose={oncancel}>
	<form class="flex flex-col gap-4" onsubmit={submit}>
		{#if error}<ErrorBanner message={error} testid="reason-error" />{/if}
		<Textarea
			id="reason-text"
			label={required ? 'Alasan (wajib)' : 'Alasan (opsional)'}
			bind:value={reason}
			maxlength={1000}
			data-testid="reason-text"
		/>
		<div class="flex justify-end gap-2">
			<Button type="button" variant="secondary" onclick={oncancel} data-testid="reason-cancel">
				Batal
			</Button>
			<Button
				type="submit"
				variant={danger ? 'danger' : 'primary'}
				loading={busy}
				data-testid="reason-confirm"
			>
				{confirmLabel}
			</Button>
		</div>
	</form>
</Modal>

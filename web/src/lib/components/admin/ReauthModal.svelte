<script lang="ts">
	import { reauth } from '#lib/api/console.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import { messageOf } from '#lib/errors.ts';
	import Modal from './Modal.svelte';

	interface Props {
		onverified: () => void | Promise<void>;
		oncancel: () => void;
	}
	let { onverified, oncancel }: Props = $props();
	let password = $state('');
	let error = $state('');
	let loading = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		loading = true;
		try {
			await reauth(password);
			password = '';
			await onverified();
		} catch (err) {
			error = messageOf(err);
		} finally {
			loading = false;
		}
	}
</script>

<Modal title="Verifikasi ulang" testid="reauth-modal" onclose={oncancel}>
	<form class="flex flex-col gap-4" onsubmit={submit}>
		<p class="text-sm text-muted">Masukkan password Anda untuk melanjutkan aksi ini.</p>
		{#if error}<ErrorBanner message={error} testid="reauth-error" />{/if}
		<Input
			id="reauth-password"
			label="Password"
			type="password"
			autocomplete="current-password"
			bind:value={password}
			required
			data-testid="reauth-password"
		/>
		<div class="flex justify-end gap-2">
			<Button type="button" variant="secondary" onclick={oncancel} data-testid="reauth-cancel">
				Batal
			</Button>
			<Button type="submit" {loading} data-testid="reauth-submit">Verifikasi</Button>
		</div>
	</form>
</Modal>

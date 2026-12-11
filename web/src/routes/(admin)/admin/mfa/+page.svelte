<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { readChallenge, verifyMfa, type MfaChallenge } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import OtpInput from '#lib/components/common/OtpInput.svelte';
	import { messageOf } from '#lib/errors.ts';

	let challenge = $state<MfaChallenge | null>(null);
	let code = $state('');
	let error = $state('');
	let loading = $state(false);
	let recoveryCodes = $state<string[]>([]);

	// Tanpa mfa_token (buka langsung) kembali ke login.
	onMount(async () => {
		challenge = readChallenge();
		if (!challenge) await goto(resolve('/(admin)/admin/login'));
	});

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!challenge) return;
		error = '';
		loading = true;
		try {
			const s = await verifyMfa(challenge.mfa_token, code.trim());
			if (s.recovery_codes?.length) recoveryCodes = s.recovery_codes;
			else await goto(resolve('/(admin)/admin/(app)/dashboard'));
		} catch (err) {
			error = messageOf(err);
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head><title>Verifikasi admin · DariDanKe</title></svelte:head>

{#if challenge}
	<h1 class="text-2xl font-semibold">Verifikasi dua langkah</h1>
	{#if recoveryCodes.length}
		<section class="flex flex-col gap-3 rounded-card border border-border-admin bg-surface p-4">
			<p class="text-sm">
				Simpan kode pemulihan ini. Setiap kode hanya berlaku sekali dan tidak ditampilkan lagi.
			</p>
			<ul class="grid grid-cols-2 gap-1 font-mono text-sm" data-testid="admin-recovery-codes">
				{#each recoveryCodes as c (c)}<li>{c}</li>{/each}
			</ul>
			<Button
				onclick={() => goto(resolve('/(admin)/admin/(app)/dashboard'))}
				data-testid="admin-recovery-done"
			>
				Sudah saya simpan
			</Button>
		</section>
	{:else}
		<form
			class="flex flex-col gap-4 rounded-card border border-border-admin bg-surface p-4"
			onsubmit={submit}
		>
			{#if challenge.totp_enrollment_required}
				<p class="text-sm">
					Daftarkan akun di aplikasi autentikator dengan kunci berikut, lalu masukkan kodenya.
				</p>
				<code
					class="break-all rounded-button bg-primary-tint p-2 text-sm"
					data-testid="admin-totp-secret"
				>
					{challenge.totp_secret}
				</code>
			{/if}
			{#if error}<ErrorBanner message={error} testid="admin-mfa-error" />{/if}
			<OtpInput id="admin-totp" testid="admin-totp" bind:value={code} />
			<Button type="submit" {loading} data-testid="admin-mfa-submit">Verifikasi</Button>
		</form>
	{/if}
{/if}

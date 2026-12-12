<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { requestResetOtp, resetPassword } from '#lib/api/seller.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import OtpInput from '#lib/components/common/OtpInput.svelte';
	import { messageOf } from '#lib/errors.ts';

	let phone = $state('');
	let otp = $state('');
	let newPassword = $state('');
	let sent = $state(false);
	let error = $state('');
	let loading = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		loading = true;
		try {
			if (!sent) {
				await requestResetOtp(phone);
				sent = true;
			} else {
				await resetPassword(phone, otp, newPassword);
				await goto(resolve('/(seller)/seller/(auth)/login'));
			}
		} catch (err) {
			error = messageOf(err);
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head><title>Lupa password · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Lupa password</h1>
<form class="flex flex-col gap-4 rounded-card bg-surface p-4 shadow-card" onsubmit={submit}>
	{#if error}<ErrorBanner message={error} testid="forgot-error" />{/if}
	<Input
		id="forgot-phone"
		label="Nomor WhatsApp"
		type="tel"
		bind:value={phone}
		required
		readonly={sent}
		data-testid="forgot-phone"
	/>
	{#if sent}
		<p class="text-sm text-muted" data-testid="forgot-sent">
			Jika nomor terdaftar, kode verifikasi dikirim ke WhatsApp.
		</p>
		<OtpInput id="forgot-otp" testid="forgot-otp" bind:value={otp} />
		<Input
			id="forgot-new-password"
			label="Password baru"
			type="password"
			autocomplete="new-password"
			bind:value={newPassword}
			required
			data-testid="forgot-new-password"
		/>
	{/if}
	<Button type="submit" variant="cta" {loading} data-testid="forgot-submit">
		{sent ? 'Ganti password' : 'Kirim kode'}
	</Button>
	<a
		class="text-sm text-primary underline focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/(auth)/login')}
	>
		Kembali ke login
	</a>
</form>

<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { safeNext } from '#lib/deep-link.ts';
	import { login } from '#lib/api/seller.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import OtpInput from '#lib/components/common/OtpInput.svelte';
	import { messageOf } from '#lib/errors.ts';

	let phone = $state('');
	let password = $state('');
	let otp = $state('');
	let otpRequired = $state(false);
	let error = $state('');
	let loading = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		loading = true;
		try {
			const r = await login(phone, password, otpRequired ? otp : undefined);
			if (r.kind === 'otp') otpRequired = true;
			else {
				// `next` hanya diikuti bila path internal /seller/... (cegah open redirect).
				const next = safeNext(page.url.searchParams.get('next'));
				// eslint-disable-next-line svelte/no-navigation-without-resolve -- path sudah divalidasi safeNext (internal /seller/...)
				if (next) await goto(next);
				else await goto(resolve('/(seller)/seller/(app)/dashboard'));
			}
		} catch (err) {
			error = messageOf(err);
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head><title>Masuk penjual · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Masuk penjual</h1>
<form class="flex flex-col gap-4 rounded-card bg-surface p-4 shadow-card" onsubmit={submit}>
	{#if error}<ErrorBanner message={error} testid="login-error" />{/if}
	<Input
		id="login-phone"
		label="Nomor WhatsApp"
		type="tel"
		autocomplete="username"
		bind:value={phone}
		required
		data-testid="login-phone"
	/>
	<Input
		id="login-password"
		label="Password"
		type="password"
		autocomplete="current-password"
		bind:value={password}
		required
		data-testid="login-password"
	/>
	{#if otpRequired}
		<p class="text-sm text-muted">Perangkat baru. Masukkan kode yang dikirim ke WhatsApp Anda.</p>
		<OtpInput id="login-otp" testid="login-otp" bind:value={otp} />
	{/if}
	<Button type="submit" variant="cta" {loading} data-testid="login-submit">Masuk</Button>
	<a
		class="text-sm text-primary underline focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/(auth)/forgot')}
	>
		Lupa password?
	</a>
</form>

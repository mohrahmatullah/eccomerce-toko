<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { login } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	let email = $state('');
	let password = $state('');
	let error = $state('');
	let loading = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		loading = true;
		try {
			await login(email, password);
			await goto(resolve('/(admin)/admin/mfa'));
		} catch (err) {
			error = messageOf(err);
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head><title>Masuk admin · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Masuk admin</h1>
<form
	class="flex flex-col gap-4 rounded-card border border-border-admin bg-surface p-4"
	onsubmit={submit}
>
	{#if error}<ErrorBanner message={error} testid="admin-login-error" />{/if}
	<Input
		id="admin-email"
		label="Email"
		type="email"
		autocomplete="username"
		bind:value={email}
		required
		data-testid="admin-email"
	/>
	<Input
		id="admin-password"
		label="Password"
		type="password"
		autocomplete="current-password"
		bind:value={password}
		required
		data-testid="admin-password"
	/>
	<Button type="submit" {loading} data-testid="admin-login-submit">Lanjut</Button>
</form>

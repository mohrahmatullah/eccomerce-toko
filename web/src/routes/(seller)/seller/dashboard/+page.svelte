<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { logout } from '#lib/api/seller.ts';
	import Button from '#lib/components/ui/Button.svelte';

	async function signOut() {
		await logout();
		await goto(resolve('/(seller)/seller/login'));
	}
</script>

<svelte:head><title>Dasbor penjual · DariDanKe</title></svelte:head>

<!-- Placeholder: isi dasbor milik change seller-landing-dashboard. -->
<h1 class="text-2xl font-semibold" data-testid="seller-dashboard">Dasbor penjual</h1>
<nav class="flex gap-2">
	<a
		class="text-primary underline focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/account')}
	>
		Akun › Sesi
	</a>
	<Button variant="secondary" onclick={signOut} data-testid="seller-logout">Keluar</Button>
</nav>

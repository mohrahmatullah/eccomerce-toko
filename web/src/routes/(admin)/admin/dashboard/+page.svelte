<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { logout } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';

	async function signOut() {
		await logout();
		await goto(resolve('/(admin)/admin/login'));
	}
</script>

<svelte:head><title>Dasbor admin · DariDanKe</title></svelte:head>

<!-- Placeholder: isi dasbor milik change admin-console. -->
<h1 class="text-2xl font-semibold" data-testid="admin-dashboard">Dasbor admin</h1>
<Button variant="secondary" onclick={signOut} data-testid="admin-logout">Keluar</Button>

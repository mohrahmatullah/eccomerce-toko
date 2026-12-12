<script lang="ts">
	import type { Snippet } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { logout } from '#lib/api/admin.ts';
	import AdminShell from '#lib/components/shell/AdminShell.svelte';

	let {
		data,
		children
	}: { data: { role: string | null; name: string | null }; children: Snippet } = $props();

	async function signOut() {
		await logout();
		await goto(resolve('/(admin)/admin/login'));
	}
</script>

<AdminShell role={data.role} name={data.name} pathname={page.url.pathname} onsignout={signOut}>
	{@render children()}
</AdminShell>

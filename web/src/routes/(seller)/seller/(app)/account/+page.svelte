<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { listSessions, revokeSession, type SessionItem } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	let sessions = $state<SessionItem[]>([]);
	let error = $state('');
	let loading = $state(true);

	async function load() {
		try {
			sessions = await listSessions();
		} catch (err) {
			if (err instanceof ApiError && err.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else error = messageOf(err);
		} finally {
			loading = false;
		}
	}
	async function revoke(id: string) {
		error = '';
		try {
			await revokeSession(id);
			await load();
		} catch (err) {
			error = messageOf(err);
		}
	}
	onMount(load);
</script>

<svelte:head><title>Sesi akun · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Sesi aktif</h1>
{#if error}<ErrorBanner message={error} testid="account-error" />{/if}
<ul class="flex flex-col gap-2" data-testid="session-list" aria-busy={loading}>
	{#each sessions as s (s.id)}
		<li class="flex items-center justify-between gap-2 rounded-card bg-surface p-4 shadow-card">
			<div>
				<p class="font-medium">{s.platform} · {s.app_pkg}</p>
				<p class="text-sm text-muted">
					Terakhir aktif {new Date(s.last_seen_at).toLocaleString('id-ID')}
				</p>
			</div>
			{#if s.current}
				<span class="text-sm text-success">Sesi ini</span>
			{:else}
				<Button variant="danger" onclick={() => revoke(s.id)} data-testid="session-revoke-{s.id}">
					Cabut
				</Button>
			{/if}
		</li>
	{/each}
</ul>
<a
	class="text-primary underline focus-visible:ring-2 focus-visible:ring-ring"
	href={resolve('/(seller)/seller/(app)/dashboard')}
>
	Kembali
</a>

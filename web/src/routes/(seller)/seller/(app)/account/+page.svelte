<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { listSessions, logout, revokeSession, type SessionItem } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Icon, { type IconName } from '#lib/components/ui/Icon.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let sessions = $state<SessionItem[]>([]);
	let error = $state('');
	let loading = $state(true);

	const hub: Array<{ label: string; hint: string; icon: IconName; href: string }> = [
		{
			label: 'Sengketa',
			hint: 'Tanggapi komplain pembeli',
			icon: 'flag',
			href: resolve('/(seller)/seller/(app)/disputes')
		},
		{
			label: 'Strike',
			hint: 'Pelanggaran dan banding',
			icon: 'alert',
			href: resolve('/(seller)/seller/(app)/strikes')
		},
		{
			label: 'Notifikasi',
			hint: 'Pemberitahuan pesanan dan toko',
			icon: 'bell',
			href: resolve('/(seller)/seller/(app)/notifications')
		}
	];

	async function load() {
		error = '';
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
	async function signOut() {
		await logout();
		await goto(resolve('/(seller)/seller/(auth)/login'));
	}
	onMount(load);
</script>

<svelte:head><title>Akun · DariDanKe</title></svelte:head>

<PageHeader title="Akun" sub="Tujuan lain, sesi perangkat, dan keluar" />

<ul class="grid gap-3 md:grid-cols-3" data-testid="account-hub">
	{#each hub as h (h.href)}
		<li>
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- href dari resolve() -->
			<a
				href={h.href}
				class="flex min-h-touch items-center gap-3 rounded-card bg-surface p-4 shadow-card hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			>
				<Icon name={h.icon} class="size-6 text-primary" />
				<span class="flex min-w-0 flex-col">
					<span class="font-semibold">{h.label}</span>
					<span class="text-sm text-muted">{h.hint}</span>
				</span>
			</a>
		</li>
	{/each}
</ul>

<h2 class="text-lg font-semibold">Sesi aktif</h2>
{#if error}<ErrorState message={error} onretry={load} testid="account-error" />{/if}
{#if loading}
	<Skeleton variant="card" lines={2} />
{:else}
	<ul class="grid gap-3 md:grid-cols-2" data-testid="session-list" aria-busy={loading}>
		{#each sessions as s (s.id)}
			<li class="flex items-center justify-between gap-3 rounded-card bg-surface p-4 shadow-card">
				<div class="min-w-0">
					<p class="truncate font-medium">{s.platform} · {s.app_pkg}</p>
					<p class="text-sm tabular-nums text-muted">
						Terakhir aktif {new Date(s.last_seen_at).toLocaleString('id-ID')}
					</p>
				</div>
				{#if s.current}
					<StatusBadge label="Sesi ini" tone="success" />
				{:else}
					<Button variant="danger" onclick={() => revoke(s.id)} data-testid="session-revoke-{s.id}">
						Cabut
					</Button>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

<div>
	<Button variant="danger" onclick={signOut} data-testid="seller-logout">Keluar</Button>
</div>

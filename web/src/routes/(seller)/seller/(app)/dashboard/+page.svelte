<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { ApiError } from '#lib/api/client.ts';
	import { getDashboard, logout, type Dashboard, type DashboardPeriod } from '#lib/api/seller.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import { messageOf } from '#lib/errors.ts';
	import { rupiah } from '#lib/components/orders/status.ts';

	let data = $state<Dashboard | null>(null);
	let period = $state<DashboardPeriod>('today');
	let loading = $state(true);
	let error = $state('');
	let forbidden = $state(false);

	const STATUS: Record<string, string> = {
		NONE: 'Anda belum mendaftarkan toko.',
		PENDING_REVIEW: 'Toko Anda sedang diverifikasi. Metrik tampil setelah toko aktif.',
		REJECTED: 'Verifikasi toko ditolak. Perbaiki data toko Anda.',
		SUSPENDED: 'Toko Anda ditangguhkan.'
	};

	async function load() {
		loading = true;
		error = '';
		try {
			data = await getDashboard(period);
		} catch (e) {
			// Sesi admin (tanpa token penjual) atau audiens salah: penolakan, bukan data.
			if (
				(e instanceof ApiError && (e.status === 403 || e.code === 'AUDIENCE_MISMATCH')) ||
				(e instanceof ApiError && e.status === 401 && localStorage.getItem('ddk_admin_role'))
			)
				forbidden = true;
			else if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/login'));
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(() => void load());

	async function signOut() {
		await logout();
		await goto(resolve('/(seller)/seller/login'));
	}
	const pct = (v: number | null) => (v === null ? '–' : `${Math.round(v)}%`);
</script>

<svelte:head><title>Dasbor penjual · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold" data-testid="seller-dashboard">Dasbor penjual</h1>
<nav class="flex flex-wrap gap-3" aria-label="Menu penjual">
	<a class="text-primary underline" href={resolve('/(seller)/seller/(app)/orders')}>Pesanan</a>
	<a class="text-primary underline" href={resolve('/(seller)/seller/(app)/notifications')}>Notifikasi</a>
	<a class="text-primary underline" href={resolve('/(seller)/seller/(app)/strikes')}>Strike</a>
	<a class="text-primary underline" href={resolve('/(seller)/seller/(app)/account')}>Akun › Sesi</a>
	<Button variant="secondary" onclick={signOut} data-testid="seller-logout">Keluar</Button>
</nav>
{#if error}<ErrorBanner message={error} />{/if}
{#if forbidden}
	<p role="alert" data-testid="dashboard-forbidden">Sesi tidak berlaku untuk aplikasi ini.</p>
{:else if loading}
	<p>Memuat…</p>
{:else if data}
	{#each data.warnings as w (w.code)}
		<p
			role="alert"
			class="rounded-card bg-surface p-3 font-medium shadow-card"
			data-testid="dashboard-warning"
		>
			{w.message}
		</p>
	{/each}
	{#if data.store_status !== 'ACTIVE'}
		<p class="rounded-card bg-surface p-4 shadow-card" data-testid="dashboard-status">
			{STATUS[data.store_status] ?? data.store_status}
		</p>
	{:else}
		<label class="flex w-fit flex-col gap-1 text-sm">
			Periode
			<select
				class="rounded-button border border-border bg-surface p-2"
				bind:value={period}
				onchange={load}
				data-testid="dashboard-period"
			>
				<option value="today">Hari ini</option>
				<option value="7d">7 hari</option>
				<option value="30d">30 hari</option>
			</select>
		</label>
		<div class="grid grid-cols-2 gap-3" data-testid="dashboard-metrics">
			<div class="rounded-card bg-surface p-4 shadow-card">
				<p class="text-sm text-muted">Pesanan</p>
				<p class="text-xl font-bold" data-testid="metric-orders">{data.orders_today}</p>
			</div>
			<div class="rounded-card bg-surface p-4 shadow-card">
				<p class="text-sm text-muted">Pendapatan tunai</p>
				<p class="text-xl font-bold" data-testid="metric-cash">{rupiah(data.cash_today)}</p>
			</div>
			<div class="rounded-card bg-surface p-4 shadow-card">
				<p class="text-sm text-muted">Tingkat penerimaan</p>
				<p class="text-xl font-bold" data-testid="metric-accept">{pct(data.accept_rate)}</p>
			</div>
			<div class="rounded-card bg-surface p-4 shadow-card">
				<p class="text-sm text-muted">Rating</p>
				<p class="text-xl font-bold" data-testid="metric-rating">
					{data.rating === null ? '–' : data.rating.toFixed(1)}
				</p>
			</div>
			<div class="rounded-card bg-surface p-4 shadow-card">
				<p class="text-sm text-muted">Strike aktif</p>
				<p class="text-xl font-bold" data-testid="metric-strikes">{data.active_strikes}</p>
			</div>
		</div>
	{/if}
{/if}

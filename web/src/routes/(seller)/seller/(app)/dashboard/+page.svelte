<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { ApiError } from '#lib/api/client.ts';
	import {
		getDashboard,
		listOrders,
		type Dashboard,
		type DashboardPeriod,
		type OrderRow
	} from '#lib/api/seller.ts';
	import { rupiah } from '#lib/components/orders/status.ts';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Icon from '#lib/components/ui/Icon.svelte';
	import LinkButton from '#lib/components/ui/LinkButton.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatCard from '#lib/components/ui/StatCard.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let data = $state<Dashboard | null>(null);
	let pending = $state<OrderRow[]>([]);
	let period = $state<DashboardPeriod>('today');
	let loading = $state(true);
	let error = $state('');
	let forbidden = $state(false);
	let now = $state(Date.now());

	const STATUS: Record<string, string> = {
		NONE: 'Anda belum mendaftarkan toko.',
		PENDING_REVIEW: 'Toko Anda sedang diverifikasi. Metrik tampil setelah toko aktif.',
		REJECTED: 'Verifikasi toko ditolak. Perbaiki data toko Anda.',
		SUSPENDED: 'Toko Anda ditangguhkan.'
	};
	const PERIODS = [
		{ value: 'today', label: 'Hari ini' },
		{ value: '7d', label: '7 hari' },
		{ value: '30d', label: '30 hari' }
	];

	async function load() {
		loading = data === null;
		error = '';
		try {
			data = await getDashboard(period);
			if (data.store_status === 'ACTIVE') {
				// Pelengkap: gagal memuat pesanan menunggu tidak menjatuhkan dasbor.
				pending = await listOrders({ status: 'PENDING_SELLER' })
					.then((r) => r.rows)
					.catch(() => []);
			}
		} catch (e) {
			// Sesi admin (tanpa token penjual) atau audiens salah: penolakan, bukan data.
			if (
				(e instanceof ApiError && (e.status === 403 || e.code === 'AUDIENCE_MISMATCH')) ||
				(e instanceof ApiError && e.status === 401 && localStorage.getItem('ddk_admin_role'))
			)
				forbidden = true;
			else if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(() => {
		void load();
		const t = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(t);
	});

	const pct = (v: number | null) => (v === null ? '–' : `${Math.round(v)}%`);
	const first = $derived(pending[0]);
	const left = $derived.by(() => {
		if (!first?.expires_at) return '';
		const s = Math.max(0, Math.floor((new Date(first.expires_at).getTime() - now) / 1000));
		return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
	});
</script>

<svelte:head><title>Dasbor penjual · DariDanKe</title></svelte:head>

<PageHeader title="Dasbor penjual" sub="Ringkasan toko Anda" testid="seller-dashboard">
	{#snippet actions()}
		{#if data?.store_status === 'ACTIVE'}
			<Select
				id="dashboard-period"
				label="Periode"
				options={PERIODS}
				bind:value={period}
				onchange={load}
				data-testid="dashboard-period"
			/>
		{/if}
	{/snippet}
</PageHeader>

{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}
{#if forbidden}
	<p role="alert" data-testid="dashboard-forbidden">Sesi tidak berlaku untuk aplikasi ini.</p>
{:else if loading}
	<Skeleton variant="card" lines={3} />
{:else if data}
	{#each data.warnings as w (w.code)}
		<div
			role="alert"
			class="flex items-start gap-2 rounded-card bg-warning-soft p-3 font-medium text-foreground"
			data-testid="dashboard-warning"
		>
			<Icon name="alert" class="mt-0.5 size-5 text-warning" />
			<span>{w.message}</span>
		</div>
	{/each}
	{#if data.store_status !== 'ACTIVE'}
		<p class="rounded-card bg-surface p-4 shadow-card" data-testid="dashboard-status">
			{STATUS[data.store_status] ?? data.store_status}
		</p>
	{:else}
		<div class="grid gap-4 xl:grid-cols-3">
			<div
				class="grid grid-cols-2 gap-3 md:grid-cols-3 xl:col-span-2"
				data-testid="dashboard-metrics"
			>
				<StatCard
					variant="app"
					label="Pesanan"
					value={String(data.orders_today)}
					testid="card-orders"
					valueTestid="metric-orders"
				/>
				<StatCard
					variant="app"
					label="Pendapatan tunai"
					value={rupiah(data.cash_today)}
					testid="card-cash"
					valueTestid="metric-cash"
				/>
				<StatCard
					variant="app"
					label="Tingkat penerimaan"
					value={pct(data.accept_rate)}
					testid="card-accept"
					valueTestid="metric-accept"
				/>
				<StatCard
					variant="app"
					label="Rating"
					value={data.rating === null ? '–' : data.rating.toFixed(1)}
					testid="card-rating"
					valueTestid="metric-rating"
				/>
				<StatCard
					variant="app"
					label="Strike aktif"
					value={String(data.active_strikes)}
					testid="card-strikes"
					valueTestid="metric-strikes"
				/>
			</div>
			<section
				class="flex flex-col gap-3 rounded-card bg-surface p-4 shadow-card"
				aria-labelledby="todo-title"
				data-testid="dashboard-todo"
			>
				<h2 id="todo-title" class="text-sm font-semibold text-muted">Perlu tindakan</h2>
				{#if first}
					<div class="flex items-center justify-between gap-3">
						<div class="min-w-0">
							<p class="truncate font-semibold">{first.order_code}</p>
							<p class="text-sm tabular-nums text-muted">
								{first.items_count} item · {rupiah(first.total_amount)}
							</p>
						</div>
						<StatusBadge label="Menunggu penjual" tone="warning" />
					</div>
					{#if left}<p class="text-sm tabular-nums" data-testid="todo-countdown">
							Sisa {left}
						</p>{/if}
					<LinkButton
						variant="cta"
						href={resolve('/(seller)/seller/(app)/orders')}
						data-testid="todo-orders"
					>
						Lihat pesanan masuk ({pending.length})
					</LinkButton>
				{:else}
					<p class="text-sm text-muted" data-testid="todo-empty">
						Tidak ada pesanan yang menunggu.
					</p>
				{/if}
			</section>
		</div>
	{/if}
{/if}

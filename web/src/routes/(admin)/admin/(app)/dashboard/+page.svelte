<script lang="ts">
	import { onMount } from 'svelte';
	import { getSummary, rupiah, type Summary } from '#lib/api/console.ts';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatCard from '#lib/components/ui/StatCard.svelte';
	import { messageOf } from '#lib/errors.ts';

	let s = $state<Summary | null>(null);
	let error = $state('');

	async function load() {
		error = '';
		try {
			s = await getSummary();
		} catch (e) {
			error = messageOf(e);
		}
	}
	onMount(load);

	const num = (n: number) => new Intl.NumberFormat('id-ID').format(n);
	const response = (sec: number | null) =>
		sec === null ? 'Belum ada data' : sec >= 60 ? `${Math.round(sec / 60)} menit` : `${sec} detik`;
</script>

<svelte:head><title>Ringkasan · Admin DariDanKe</title></svelte:head>

<PageHeader title="Ringkasan" sub="Kondisi operasional hari ini" testid="admin-dashboard" />
{#if error}<ErrorState message={error} onretry={load} />{/if}
{#if s}
	<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 2xl:grid-cols-4">
		<StatCard label="Pesanan hari ini" value={num(s.orders_today)} testid="kpi-orders-today" />
		<StatCard label="Pesanan berjalan" value={num(s.orders_active)} testid="kpi-orders-active" />
		<StatCard
			label="GMV hari ini"
			value={rupiah(s.gmv_today)}
			hint="Pesanan terkirim"
			testid="kpi-gmv"
		/>
		<StatCard
			label="Tingkat batal (7 hari)"
			value="{new Intl.NumberFormat('id-ID').format(s.cancel_rate_pct)}%"
			testid="kpi-cancel-rate"
		/>
		<StatCard
			label="Rata-rata respons penjual"
			value={response(s.avg_seller_response_sec)}
			hint="7 hari terakhir"
			testid="kpi-response"
		/>
		<StatCard
			label="Sengketa terbuka"
			value={num(s.disputes_open)}
			alert={s.disputes_sla_breached > 0
				? `${num(s.disputes_sla_breached)} melewati batas SLA`
				: undefined}
			testid="kpi-disputes"
		/>
		<StatCard label="Toko menunggu persetujuan" value={num(s.stores_pending)} testid="kpi-stores" />
		<StatCard
			label="WhatsApp gagal (24 jam)"
			value={num(s.wa_failed_24h)}
			alert={s.wa_failed_24h > 0 ? 'Periksa Log WA' : undefined}
			testid="kpi-wa-failed"
		/>
		<StatCard
			label="Insiden lokasi palsu (24 jam)"
			value={num(s.gps_mock_incidents_24h)}
			testid="kpi-gps-mock"
		/>
	</div>
{:else if !error}
	<Skeleton variant="card" lines={3} />
{/if}

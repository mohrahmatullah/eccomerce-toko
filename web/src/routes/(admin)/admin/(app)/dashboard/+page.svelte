<script lang="ts">
	import { onMount } from 'svelte';
	import { getSummary, rupiah, type Summary } from '#lib/api/console.ts';
	import KpiCard from '#lib/components/admin/KpiCard.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	let s = $state<Summary | null>(null);
	let error = $state('');

	onMount(async () => {
		try {
			s = await getSummary();
		} catch (e) {
			error = messageOf(e);
		}
	});

	const num = (n: number) => new Intl.NumberFormat('id-ID').format(n);
	const response = (sec: number | null) =>
		sec === null ? 'Belum ada data' : sec >= 60 ? `${Math.round(sec / 60)} menit` : `${sec} detik`;
</script>

<svelte:head><title>Ringkasan · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold" data-testid="admin-dashboard">Ringkasan</h1>
{#if error}<ErrorBanner message={error} />{/if}
{#if s}
	<div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<KpiCard label="Pesanan hari ini" value={num(s.orders_today)} testid="kpi-orders-today" />
		<KpiCard label="Pesanan berjalan" value={num(s.orders_active)} testid="kpi-orders-active" />
		<KpiCard
			label="GMV hari ini"
			value={rupiah(s.gmv_today)}
			hint="Pesanan terkirim"
			testid="kpi-gmv"
		/>
		<KpiCard
			label="Tingkat batal (7 hari)"
			value="{new Intl.NumberFormat('id-ID').format(s.cancel_rate_pct)}%"
			testid="kpi-cancel-rate"
		/>
		<KpiCard
			label="Rata-rata respons penjual"
			value={response(s.avg_seller_response_sec)}
			hint="7 hari terakhir"
			testid="kpi-response"
		/>
		<KpiCard
			label="Sengketa terbuka"
			value={num(s.disputes_open)}
			alert={s.disputes_sla_breached > 0
				? `${num(s.disputes_sla_breached)} melewati batas SLA`
				: undefined}
			testid="kpi-disputes"
		/>
		<KpiCard label="Toko menunggu persetujuan" value={num(s.stores_pending)} testid="kpi-stores" />
		<KpiCard
			label="WhatsApp gagal (24 jam)"
			value={num(s.wa_failed_24h)}
			alert={s.wa_failed_24h > 0 ? 'Periksa Log WA' : undefined}
			testid="kpi-wa-failed"
		/>
		<KpiCard
			label="Insiden lokasi palsu (24 jam)"
			value={num(s.gps_mock_incidents_24h)}
			testid="kpi-gps-mock"
		/>
	</div>
{:else if !error}
	<p>Memuat…</p>
{/if}

<script lang="ts">
	import { onMount } from 'svelte';
	import { listFraudFlags, type FraudFlagRow, type FraudFlagStatus } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import { messageOf } from '#lib/errors.ts';

	// Jenis pola SEC-24 (docs/fraud.md). Jenis lain tetap tampil memakai kodenya.
	const KINDS: Record<string, string> = {
		CANCEL_BURST_DEVICE: 'Pembatalan beruntun satu perangkat',
		REPEAT_STORE_CANCEL: 'Pembatalan berulang ke satu toko',
		MULTI_ACCOUNT_DEVICE: 'Banyak akun satu perangkat',
		MOCK_GPS_REPEAT: 'GPS palsu berulang',
		SELLER_SUSPENDED: 'Penjual ditangguhkan'
	};
	const kindOptions = [
		{ value: '', label: 'Semua jenis' },
		...Object.entries(KINDS).map(([value, label]) => ({ value, label }))
	];
	const statusOptions = [
		{ value: 'OPEN', label: 'Terbuka' },
		{ value: 'REVIEWED', label: 'Sudah ditinjau' }
	];

	const fmt = new Intl.DateTimeFormat('id-ID', {
		dateStyle: 'medium',
		timeStyle: 'short',
		timeZone: 'Asia/Jakarta'
	});
	const when = (iso: string) => fmt.format(new Date(iso));
	const short = (id: string) => (id.length > 14 ? `${id.slice(0, 8)}…${id.slice(-4)}` : id);
	const detailText = (d: FraudFlagRow['detail']) =>
		Object.entries(d ?? {})
			.map(([k, v]) => `${k}: ${v}`)
			.join(', ') || '-';

	let status = $state<FraudFlagStatus>('OPEN');
	let kind = $state('');
	let rows = $state<FraudFlagRow[]>([]);
	let loading = $state(true);
	let error = $state('');

	async function load() {
		error = '';
		loading = rows.length === 0;
		try {
			rows = await listFraudFlags({ status, kind: kind || undefined });
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	onMount(() => void load());

	const columns: Column<FraudFlagRow>[] = [
		{ key: 'time', label: 'Waktu', custom: true, value: (f) => f.created_at },
		{ key: 'kind', label: 'Jenis', custom: true, value: (f) => KINDS[f.kind] ?? f.kind },
		{ key: 'subject', label: 'Subjek', custom: true, value: (f) => f.subject_type },
		{ key: 'detail', label: 'Detail', value: (f) => detailText(f.detail) },
		{ key: 'status', label: 'Status', custom: true, value: (f) => f.status }
	];
</script>

<svelte:head><title>Flag fraud · Admin DariDanKe</title></svelte:head>

<PageHeader
	title="Flag fraud"
	sub="Antrean tanda otomatis dari pola SEC-24, terbaru dulu (maksimal 100). Hanya baca: tindakan (reset strike, blacklist) dilakukan di halaman pembeli atau toko terkait."
/>

<form
	class="grid grid-cols-1 items-end gap-4 rounded-card border border-border-admin bg-surface p-4 md:grid-cols-3"
	onsubmit={(e) => {
		e.preventDefault();
		void load();
	}}
>
	<Select id="f-status" label="Status" bind:value={status} options={statusOptions} />
	<Select id="f-kind" label="Jenis" bind:value={kind} options={kindOptions} />
	<Button type="submit" {loading}>Terapkan</Button>
</form>

<ResponsiveTable
	caption="Flag fraud"
	testid="flags-table"
	rowTestid="flag-row"
	emptyTestid="flags-empty"
	errorTestid="flags-error"
	{columns}
	{rows}
	{loading}
	{error}
	onretry={load}
	emptyTitle="Tidak ada flag untuk filter ini"
	emptyMessage="Ubah status atau jenis untuk melihat flag lain."
>
	{#snippet cell(f, c)}
		{#if c.key === 'time'}
			<span class="tabular-nums">{when(f.created_at)}</span>
		{:else if c.key === 'kind'}
			{@render kindCell(f)}
		{:else if c.key === 'subject'}
			{@render subject(f)}
		{:else}
			{@render badge(f)}
		{/if}
	{/snippet}
	{#snippet card(f)}
		<div class="flex items-center justify-between gap-3">
			<span class="font-medium">{KINDS[f.kind] ?? f.kind}</span>
			{@render badge(f)}
		</div>
		<p class="text-sm tabular-nums text-muted">{when(f.created_at)}</p>
		<p class="mt-1 text-sm">
			{f.subject_type} · <span title={f.subject_id}>{short(f.subject_id)}</span>
		</p>
		<p class="text-sm text-muted [overflow-wrap:anywhere]">{detailText(f.detail)}</p>
	{/snippet}
</ResponsiveTable>

{#snippet kindCell(f: FraudFlagRow)}
	<span class="font-medium">{KINDS[f.kind] ?? f.kind}</span>
	<span class="block text-muted">{f.kind}</span>
{/snippet}

{#snippet subject(f: FraudFlagRow)}
	<span class="text-muted">{f.subject_type}</span>
	<span class="block" title={f.subject_id}>{short(f.subject_id)}</span>
{/snippet}

{#snippet badge(f: FraudFlagRow)}
	<StatusBadge
		label={f.status === 'OPEN' ? 'Terbuka' : 'Sudah ditinjau'}
		tone={f.status === 'OPEN' ? 'warning' : 'neutral'}
	/>
{/snippet}

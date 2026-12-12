<script lang="ts">
	import { onMount } from 'svelte';
	import { listFraudFlags, type FraudFlagRow, type FraudFlagStatus } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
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
		loading = true;
		try {
			rows = await listFraudFlags({ status, kind: kind || undefined });
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	onMount(() => void load());
</script>

<svelte:head><title>Flag fraud · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Flag fraud</h1>
<p class="text-sm text-muted">
	Antrean tanda otomatis dari pola SEC-24, terbaru dulu (maksimal 100). Hanya baca: tindakan (reset
	strike, blacklist) dilakukan di halaman pembeli atau toko terkait.
</p>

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

{#if error}<ErrorBanner message={error} testid="flags-error" />{/if}

<Table caption="Flag fraud" testid="flags-table">
	{#snippet head()}
		<th class="px-3 font-medium">Waktu</th>
		<th class="px-3 font-medium">Jenis</th>
		<th class="px-3 font-medium">Subjek</th>
		<th class="px-3 font-medium">Detail</th>
		<th class="px-3 font-medium">Status</th>
	{/snippet}
	{#each rows as f (f.id)}
		<tr data-testid="flag-row">
			<td class="px-3">{when(f.created_at)}</td>
			<td class="px-3">
				<span class="font-medium">{KINDS[f.kind] ?? f.kind}</span>
				<span class="block text-muted">{f.kind}</span>
			</td>
			<td class="px-3">
				<span class="text-muted">{f.subject_type}</span>
				<span class="block" title={f.subject_id}>{short(f.subject_id)}</span>
			</td>
			<td class="px-3">{detailText(f.detail)}</td>
			<td class="px-3">
				<StatusBadge
					label={f.status === 'OPEN' ? 'Terbuka' : 'Sudah ditinjau'}
					tone={f.status === 'OPEN' ? 'warning' : 'neutral'}
				/>
			</td>
		</tr>
	{/each}
</Table>

{#if !loading && rows.length === 0 && !error}
	<p class="text-sm text-muted" data-testid="flags-empty">Tidak ada flag untuk filter ini.</p>
{/if}

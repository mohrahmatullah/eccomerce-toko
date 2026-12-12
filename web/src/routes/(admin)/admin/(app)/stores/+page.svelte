<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listStores, type StoreRow, type StoreStatus } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const statusOptions = [
		{ value: '', label: 'Semua status' },
		{ value: 'PENDING_REVIEW', label: 'Menunggu tinjauan' },
		{ value: 'ACTIVE', label: 'Aktif' },
		{ value: 'REJECTED', label: 'Ditolak' },
		{ value: 'SUSPENDED', label: 'Ditangguhkan' }
	];
	const label: Record<StoreStatus, string> = {
		PENDING_REVIEW: 'Menunggu tinjauan',
		ACTIVE: 'Aktif',
		REJECTED: 'Ditolak',
		SUSPENDED: 'Ditangguhkan'
	};
	const tone = (s: StoreStatus) =>
		s === 'ACTIVE' ? 'success' : s === 'PENDING_REVIEW' ? 'warning' : 'danger';

	let filter = $state('PENDING_REVIEW');
	let rows = $state<StoreRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load() {
		loading = rows.length === 0;
		error = '';
		try {
			rows = await listStores((filter || undefined) as StoreStatus | undefined);
		} catch (err) {
			if (err instanceof ApiError && err.status === 403) denied = true;
			else error = messageOf(err);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<StoreRow>[] = [
		{ key: 'name', label: 'Toko', custom: true, value: (s) => s.name },
		{
			key: 'loc',
			label: 'Lokasi',
			value: (s) => (s.location_pending ? 'Menunggu persetujuan' : '')
		},
		{ key: 'status', label: 'Status', custom: true, value: (s) => label[s.status] }
	];
</script>

<svelte:head><title>Toko · Admin DariDanKe</title></svelte:head>

<PageHeader title="Toko" sub="Tinjau dan kelola toko penjual" />

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="max-w-xs">
		<Select
			id="store-status"
			label="Status"
			options={statusOptions}
			bind:value={filter}
			onchange={load}
		/>
	</div>
	<ResponsiveTable
		caption="Daftar toko"
		testid="admin-stores"
		emptyTestid="stores-empty"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Tidak ada toko untuk status ini"
		emptyMessage="Pilih status lain untuk melihat toko."
	>
		{#snippet cell(s, c)}
			{#if c.key === 'name'}
				{@render name(s)}
			{:else}
				<StatusBadge label={label[s.status]} tone={tone(s.status)} />
			{/if}
		{/snippet}
		{#snippet card(s)}
			<div class="flex items-center justify-between gap-3">
				{@render name(s)}
				<StatusBadge label={label[s.status]} tone={tone(s.status)} />
			</div>
			{#if s.location_pending}<p class="mt-1 text-sm text-muted">
					Lokasi menunggu persetujuan
				</p>{/if}
		{/snippet}
	</ResponsiveTable>
{/if}

{#snippet name(s: StoreRow)}
	<a
		class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(admin)/admin/(app)/stores/[id]', { id: s.id })}
	>
		{s.name}
	</a>
{/snippet}

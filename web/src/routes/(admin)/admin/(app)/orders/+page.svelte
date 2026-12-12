<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listAdminOrders, type AdminOrderRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import { rupiah, statusLabel, statusTone, STATUS_LABEL } from '#lib/components/orders/status.ts';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const options = [
		{ value: '', label: 'Semua status' },
		...Object.entries(STATUS_LABEL).map(([value, label]) => ({ value, label }))
	];
	let status = $state('');
	let stuck = $state('');
	let rows = $state<AdminOrderRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load() {
		loading = rows.length === 0;
		error = '';
		try {
			rows = (await listAdminOrders({ status: status || undefined, stuck: stuck === 'true' })).rows;
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<AdminOrderRow>[] = [
		{ key: 'code', label: 'Kode', custom: true, value: (o) => o.order_code },
		{ key: 'store', label: 'Toko', value: (o) => o.store.name },
		{ key: 'total', label: 'Total', kind: 'number', value: (o) => o.total_amount },
		{ key: 'status', label: 'Status', custom: true, value: (o) => statusLabel(o.status) },
		{ key: 'stuck', label: 'Macet', custom: true, value: (o) => (o.stuck ? 'Macet' : '') }
	];
</script>

<svelte:head><title>Pesanan · Admin DariDanKe</title></svelte:head>

<PageHeader title="Pesanan" sub="Pantau pesanan lintas toko" />

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="grid max-w-lg gap-3 sm:grid-cols-2">
		<Select id="f-status" label="Status" {options} bind:value={status} onchange={load} />
		<Select
			id="f-stuck"
			label="Macet"
			options={[
				{ value: '', label: 'Semua' },
				{ value: 'true', label: 'Hanya macet' }
			]}
			bind:value={stuck}
			onchange={load}
		/>
	</div>
	<ResponsiveTable
		caption="Daftar pesanan"
		testid="admin-orders"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Tidak ada pesanan"
		emptyMessage="Ubah filter status untuk melihat pesanan lain."
	>
		{#snippet cell(o, c)}
			{#if c.key === 'code'}
				{@render code(o)}
			{:else if c.key === 'status'}
				<StatusBadge label={statusLabel(o.status)} tone={statusTone(o.status)} />
			{:else if o.stuck}
				<span data-testid="stuck-flag">
					<StatusBadge label="Macet" tone="warning" testid="stuck-badge" />
				</span>
			{/if}
		{/snippet}
		{#snippet card(o)}
			<div class="flex items-center justify-between gap-3">
				{@render code(o)}
				<StatusBadge label={statusLabel(o.status)} tone={statusTone(o.status)} />
			</div>
			<p class="mt-1 text-sm text-muted">{o.store.name}</p>
			<div class="mt-1 flex items-center justify-between gap-3">
				<span class="tabular-nums">{rupiah(o.total_amount)}</span>
				{#if o.stuck}
					<span data-testid="stuck-flag">
						<StatusBadge label="Macet" tone="warning" testid="stuck-badge" />
					</span>
				{/if}
			</div>
		{/snippet}
	</ResponsiveTable>
{/if}

{#snippet code(o: AdminOrderRow)}
	<a
		class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(admin)/admin/(app)/orders/[id]', { id: o.id })}
	>
		{o.order_code}
	</a>
{/snippet}

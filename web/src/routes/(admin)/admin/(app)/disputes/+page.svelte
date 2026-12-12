<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listAdminDisputes, type DisputeRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import {
		DISPUTE_STATUS_LABEL,
		disputeLabel,
		disputeTone,
		reasonLabel,
		refundLabel
	} from '#lib/components/disputes/labels.ts';
	import { rupiah } from '#lib/components/orders/status.ts';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const options = [
		{ value: '', label: 'Semua status' },
		...Object.entries(DISPUTE_STATUS_LABEL).map(([value, label]) => ({ value, label }))
	];
	let status = $state('');
	let queue = $state('true');
	let rows = $state<DisputeRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load() {
		loading = rows.length === 0;
		error = '';
		try {
			rows = (await listAdminDisputes({ status: status || undefined, queue: queue === 'true' }))
				.rows;
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<DisputeRow>[] = [
		{ key: 'order', label: 'Pesanan', custom: true, value: (d) => d.order_code },
		{ key: 'store', label: 'Toko', value: (d) => d.store.name },
		{ key: 'reason', label: 'Alasan', value: (d) => reasonLabel(d.reason) },
		{ key: 'amount', label: 'Diminta', kind: 'number', value: (d) => d.requested_amount },
		{ key: 'status', label: 'Status', custom: true, value: (d) => disputeLabel(d.status) },
		{ key: 'flags', label: 'Penanda', custom: true, value: () => '' }
	];
</script>

<svelte:head><title>Sengketa · Admin DariDanKe</title></svelte:head>

<PageHeader title="Sengketa" sub="Antrean sengketa berurut SLA" />

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="grid max-w-lg gap-3 sm:grid-cols-2">
		<Select
			id="f-queue"
			label="Tampilan"
			options={[
				{ value: 'true', label: 'Antrean (urut SLA)' },
				{ value: 'false', label: 'Semua' }
			]}
			bind:value={queue}
			onchange={load}
		/>
		<Select id="f-status" label="Status" {options} bind:value={status} onchange={load} />
	</div>
	<ResponsiveTable
		caption="Antrean sengketa"
		testid="admin-disputes"
		rowTestid="dispute-row"
		emptyTestid="disputes-empty"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Tidak ada sengketa"
		emptyMessage="Ubah tampilan atau status untuk melihat sengketa lain."
	>
		{#snippet cell(d, c)}
			{#if c.key === 'order'}
				{@render order(d)}
			{:else if c.key === 'status'}
				<StatusBadge label={disputeLabel(d.status)} tone={disputeTone(d.status)} />
			{:else}
				{@render flags(d)}
			{/if}
		{/snippet}
		{#snippet card(d)}
			<div class="flex items-center justify-between gap-3">
				{@render order(d)}
				<StatusBadge label={disputeLabel(d.status)} tone={disputeTone(d.status)} />
			</div>
			<p class="mt-1 text-sm text-muted">{d.store.name} · {reasonLabel(d.reason)}</p>
			<p class="text-sm tabular-nums">{rupiah(d.requested_amount)}</p>
			<div class="mt-1 flex flex-wrap items-center gap-2">{@render flags(d)}</div>
		{/snippet}
	</ResponsiveTable>
{/if}

{#snippet order(d: DisputeRow)}
	<a
		class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(admin)/admin/(app)/disputes/[id]', { id: d.id })}
	>
		{d.order_code}
	</a>
{/snippet}

{#snippet flags(d: DisputeRow)}
	{#if d.sla_overdue}<StatusBadge label="Lewat SLA" tone="danger" testid="sla-overdue" />{/if}
	{#if d.refund?.buyer_reported_not_received}
		<StatusBadge label="Dilaporkan belum diterima" tone="warning" testid="refund-reported" />
	{:else if d.refund}
		<span class="text-sm text-muted">{refundLabel(d.refund.status)}</span>
	{/if}
{/snippet}

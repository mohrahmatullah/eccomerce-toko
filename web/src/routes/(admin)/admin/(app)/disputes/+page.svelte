<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listAdminDisputes, type DisputeRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import {
		DISPUTE_STATUS_LABEL,
		disputeLabel,
		disputeTone,
		reasonLabel,
		refundLabel
	} from '#lib/components/disputes/labels.ts';
	import { rupiah } from '#lib/components/orders/status.ts';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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
		loading = true;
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
</script>

<svelte:head><title>Sengketa · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Sengketa</h1>

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="flex max-w-lg gap-3">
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
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading}
		<p>Memuat…</p>
	{:else if rows.length === 0}
		<p data-testid="disputes-empty">Tidak ada sengketa.</p>
	{:else}
		<Table caption="Antrean sengketa" testid="admin-disputes">
			{#snippet head()}
				<th class="px-3">Pesanan</th><th class="px-3">Toko</th><th class="px-3">Alasan</th>
				<th class="px-3">Diminta</th><th class="px-3">Status</th><th class="px-3">Penanda</th>
			{/snippet}
			{#each rows as d (d.id)}
				<tr data-testid="dispute-row">
					<td class="px-3">
						<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- href dari resolve() -->
						<a
							class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
							href={resolve('/(admin)/admin/(app)/disputes/[id]', { id: d.id })}
						>
							{d.order_code}
						</a>
					</td>
					<td class="px-3">{d.store.name}</td>
					<td class="px-3">{reasonLabel(d.reason)}</td>
					<td class="px-3">{rupiah(d.requested_amount)}</td>
					<td class="px-3">
						<StatusBadge label={disputeLabel(d.status)} tone={disputeTone(d.status)} />
					</td>
					<td class="px-3">
						{#if d.sla_overdue}<StatusBadge
								label="Lewat SLA"
								tone="danger"
								testid="sla-overdue"
							/>{/if}
						{#if d.refund?.buyer_reported_not_received}
							<StatusBadge
								label="Dilaporkan belum diterima"
								tone="warning"
								testid="refund-reported"
							/>
						{:else if d.refund}
							<span class="text-sm text-muted">{refundLabel(d.refund.status)}</span>
						{/if}
					</td>
				</tr>
			{/each}
		</Table>
	{/if}
{/if}

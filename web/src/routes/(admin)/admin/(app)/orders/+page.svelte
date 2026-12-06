<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listAdminOrders, type AdminOrderRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { rupiah, statusLabel, statusTone, STATUS_LABEL } from '#lib/components/orders/status.ts';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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
		loading = true;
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
</script>

<svelte:head><title>Pesanan · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Pesanan</h1>

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="flex max-w-lg gap-3">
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
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading}
		<p>Memuat…</p>
	{:else if rows.length === 0}
		<p data-testid="orders-empty">Tidak ada pesanan.</p>
	{:else}
		<Table caption="Daftar pesanan" testid="admin-orders">
			{#snippet head()}
				<th class="px-3">Kode</th><th class="px-3">Toko</th><th class="px-3">Total</th>
				<th class="px-3">Status</th><th class="px-3">Macet</th>
			{/snippet}
			{#each rows as o (o.id)}
				<tr>
					<td class="px-3">
						<a
							class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
							href={resolve('/(admin)/admin/(app)/orders/[id]', { id: o.id })}
						>
							{o.order_code}
						</a>
					</td>
					<td class="px-3">{o.store.name}</td>
					<td class="px-3">{rupiah(o.total_amount)}</td>
					<td class="px-3">
						<StatusBadge label={statusLabel(o.status)} tone={statusTone(o.status)} />
					</td>
					<td class="px-3">
						{#if o.stuck}<span data-testid="stuck-flag">
								<StatusBadge label="Macet" tone="warning" testid="stuck-badge" />
							</span>{/if}
					</td>
				</tr>
			{/each}
		</Table>
	{/if}
{/if}

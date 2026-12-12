<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { acceptOrder, exportOrdersCsv, listOrders, type OrderRow } from '#lib/api/seller.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import OrderCard from '#lib/components/orders/OrderCard.svelte';
	import { STATUS_LABEL } from '#lib/components/orders/status.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import { messageOf } from '#lib/errors.ts';

	const options = [
		{ value: '', label: 'Semua status' },
		...Object.entries(STATUS_LABEL).map(([value, label]) => ({ value, label }))
	];
	let status = $state('PENDING_SELLER');
	let rows = $state<OrderRow[]>([]);
	let loading = $state(true);
	let error = $state('');

	async function load() {
		error = '';
		try {
			rows = (await listOrders({ status: status || undefined })).rows;
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	async function accept(o: OrderRow) {
		error = '';
		try {
			await acceptOrder(o.id, o.version);
			await load();
		} catch (e) {
			error = messageOf(e);
			await load();
		}
	}
	async function download() {
		try {
			const url = URL.createObjectURL(await exportOrdersCsv());
			const a = document.createElement('a');
			a.href = url;
			a.download = 'pesanan.csv';
			a.click();
			URL.revokeObjectURL(url);
		} catch (e) {
			error = messageOf(e);
		}
	}
	onMount(() => {
		void load();
		// Pembaruan berkala (SSE butuh header Authorization, jadi polling ringan).
		const t = setInterval(load, 15000);
		return () => clearInterval(t);
	});
</script>

<svelte:head><title>Pesanan · DariDanKe</title></svelte:head>

<div class="flex flex-wrap items-end justify-between gap-4">
	<h1 class="text-2xl font-semibold">Pesanan</h1>
	<Button variant="secondary" onclick={download} data-testid="orders-export">Ekspor CSV</Button>
</div>

<div class="max-w-xs">
	<Select id="order-status" label="Status" {options} bind:value={status} onchange={load} />
</div>
{#if error}<ErrorBanner message={error} />{/if}
{#if loading}
	<p>Memuat…</p>
{:else if rows.length === 0}
	<p data-testid="orders-empty">Belum ada pesanan untuk status ini.</p>
{:else}
	<ul class="flex flex-col gap-3" data-testid="orders-list">
		{#each rows as o (o.id)}
			<li class="flex flex-col gap-2">
				<OrderCard order={o} href={resolve('/(seller)/seller/(app)/orders/[id]', { id: o.id })} />
				{#if o.status === 'PENDING_SELLER'}
					<div class="flex gap-2">
						<Button variant="cta" onclick={() => accept(o)} data-testid="order-accept">
							Terima
						</Button>
						<a
							class="inline-flex min-h-button items-center rounded-button border border-border px-4 font-semibold hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
							href={resolve('/(seller)/seller/(app)/orders/[id]', { id: o.id })}
						>
							Tolak / detail
						</a>
					</div>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { acceptOrder, exportOrdersCsv, listOrders, type OrderRow } from '#lib/api/seller.ts';
	import OrderCard from '#lib/components/orders/OrderCard.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import EmptyState from '#lib/components/ui/EmptyState.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import LinkButton from '#lib/components/ui/LinkButton.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import Tabs from '#lib/components/ui/Tabs.svelte';
	import { messageOf } from '#lib/errors.ts';

	const TABS = [
		{ value: 'PENDING_SELLER', label: 'Menunggu' },
		{ value: 'ACCEPTED', label: 'Diterima' },
		{ value: 'OUT_FOR_DELIVERY', label: 'Diantar' },
		{ value: 'COMPLETED', label: 'Selesai' },
		{ value: '', label: 'Semua' }
	];
	let status = $state('PENDING_SELLER');
	let rows = $state<OrderRow[]>([]);
	let loading = $state(true);
	let error = $state('');

	async function load() {
		error = '';
		try {
			// Data lama tetap tampil bila pemuatan ulang gagal; hanya pita galat yang muncul.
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

<PageHeader title="Pesanan" sub="Pesanan masuk dari pembeli sekitar Anda">
	{#snippet actions()}
		<Button variant="secondary" onclick={download} data-testid="orders-export">Ekspor CSV</Button>
	{/snippet}
</PageHeader>

<Tabs label="Filter status pesanan" tabs={TABS} bind:value={status} onchange={load} />

{#if error}<ErrorState message={error} onretry={load} />{/if}
{#if loading}
	<Skeleton variant="card" lines={4} />
{:else if rows.length === 0}
	{#if !error}
		<EmptyState
			testid="orders-empty"
			title="Belum ada pesanan"
			message="Ubah filter status untuk melihat pesanan lain."
		/>
	{/if}
{:else}
	<ul
		class="grid gap-3 md:grid-cols-2 xl:grid-cols-3"
		data-testid="orders-list"
		aria-busy={loading}
	>
		{#each rows as o (o.id)}
			<li class="flex min-w-0 flex-col gap-2">
				<OrderCard order={o} href={resolve('/(seller)/seller/(app)/orders/[id]', { id: o.id })} />
				{#if o.status === 'PENDING_SELLER'}
					<div class="flex gap-2">
						<Button onclick={() => accept(o)} data-testid="order-accept">Terima</Button>
						<LinkButton
							variant="secondary"
							href={resolve('/(seller)/seller/(app)/orders/[id]', { id: o.id })}
						>
							Tolak / detail
						</LinkButton>
					</div>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

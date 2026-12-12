<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import {
		deleteProduct,
		listProducts,
		setProductsStatus,
		setStock,
		type Product
	} from '#lib/api/seller.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import EmptyState from '#lib/components/ui/EmptyState.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import LinkButton from '#lib/components/ui/LinkButton.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { rupiah } from '#lib/components/orders/status.ts';
	import { messageOf } from '#lib/errors.ts';

	let rows = $state<Product[]>([]);
	let q = $state('');
	let status = $state('');
	let loading = $state(true);
	let error = $state('');
	let notice = $state('');
	let selected = $state<string[]>([]);
	let stockDraft = $state<Record<string, string>>({});
	let next = $state<string | null>(null);

	async function load(more = false) {
		// Pemuatan pertama menampilkan kerangka; muat ulang menjaga data lama tetap tampil.
		loading = rows.length === 0;
		error = '';
		try {
			const r = await listProducts({ q, status, cursor: more && next ? next : undefined });
			rows = more ? [...rows, ...r.rows] : r.rows;
			next = r.nextCursor;
			stockDraft = Object.fromEntries(rows.map((p) => [p.id, String(p.stock)]));
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	async function act(fn: () => Promise<unknown>, done: string) {
		error = notice = '';
		try {
			await fn();
			notice = done;
			selected = [];
			await load();
		} catch (e) {
			error = messageOf(e);
		}
	}

	const fmt = (n: number) => String(n).replace('.', ',');
	onMount(() => load());
</script>

<svelte:head><title>Produk · DariDanKe</title></svelte:head>

<PageHeader title="Produk" sub="Kelola katalog, harga, dan stok">
	{#snippet actions()}
		<LinkButton
			variant="cta"
			href={resolve('/(seller)/seller/(app)/products/new')}
			data-testid="prd-add"
		>
			Tambah produk
		</LinkButton>
	{/snippet}
</PageHeader>

<form
	class="grid items-end gap-3 sm:grid-cols-[1fr_12rem_auto]"
	onsubmit={(e) => {
		e.preventDefault();
		load();
	}}
>
	<Input
		id="prd-q"
		label="Cari nama"
		type="search"
		autocomplete="off"
		bind:value={q}
		data-testid="prd-search"
	/>
	<Select
		id="prd-filter"
		label="Status"
		options={[
			{ value: '', label: 'Semua' },
			{ value: 'ACTIVE', label: 'Aktif' },
			{ value: 'INACTIVE', label: 'Nonaktif' }
		]}
		bind:value={status}
	/>
	<Button type="submit" variant="secondary">Cari</Button>
</form>

{#if selected.length}
	<div class="flex gap-2">
		<Button
			type="button"
			variant="secondary"
			onclick={() => act(() => setProductsStatus(selected, 'ACTIVE'), 'Produk diaktifkan.')}
			data-testid="prd-bulk-on"
		>
			Aktifkan ({selected.length})
		</Button>
		<Button
			type="button"
			variant="secondary"
			onclick={() => act(() => setProductsStatus(selected, 'INACTIVE'), 'Produk dinonaktifkan.')}
			data-testid="prd-bulk-off"
		>
			Nonaktifkan ({selected.length})
		</Button>
	</div>
{/if}

{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if error}<ErrorState message={error} onretry={() => load()} />{/if}

{#if loading}
	<Skeleton variant="card" lines={4} />
{:else if rows.length === 0}
	{#if !error}
		<EmptyState
			testid="prd-empty"
			title="Belum ada produk"
			message="Tambahkan produk pertama Anda dengan tombol Tambah produk."
		/>
	{/if}
{:else}
	<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
		{#each rows as p (p.id)}
			<li
				class="flex min-w-0 flex-col gap-3 rounded-card bg-surface p-4 shadow-card"
				data-testid="prd-item"
			>
				<div class="flex items-start gap-2">
					<label class="inline-flex size-11 shrink-0 items-center justify-center" for="sel-{p.id}">
						<input
							id="sel-{p.id}"
							type="checkbox"
							aria-label="Pilih {p.name}"
							bind:group={selected}
							value={p.id}
						/>
					</label>
					<div class="flex min-w-0 flex-1 flex-col gap-1">
						<a
							class="truncate font-semibold hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
							href={resolve('/(seller)/seller/(app)/products/[id]', { id: p.id })}
						>
							{p.name}
						</a>
						<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
							<span class="tabular-nums" data-testid="prd-price-cell">
								{rupiah(p.price)} / {p.unit}
							</span>
							<StatusBadge
								label={p.sold_out ? 'Habis' : p.status === 'ACTIVE' ? 'Aktif' : 'Nonaktif'}
								tone={p.sold_out ? 'danger' : p.status === 'ACTIVE' ? 'success' : 'warning'}
							/>
						</div>
					</div>
				</div>
				{#if p.moderation_flag}<p class="text-sm" data-testid="prd-moderation">
						Produk menunggu moderasi.
					</p>{/if}
				<div class="flex flex-wrap items-end gap-2">
					<div class="w-28">
						<Input
							id="stock-{p.id}"
							label="Stok ({fmt(p.stock)})"
							inputmode="decimal"
							autocomplete="off"
							bind:value={stockDraft[p.id]}
							data-testid="prd-stock-inline"
						/>
					</div>
					<Button
						type="button"
						variant="secondary"
						onclick={() => act(() => setStock(p.id, Number(stockDraft[p.id])), 'Stok disimpan.')}
						data-testid="prd-stock-save"
					>
						Simpan stok
					</Button>
					<Button
						type="button"
						variant="danger"
						onclick={() => act(() => deleteProduct(p.id), 'Produk dihapus.')}
					>
						Hapus
					</Button>
				</div>
			</li>
		{/each}
	</ul>
	{#if next}<Button type="button" variant="secondary" onclick={() => load(true)}>
			Muat lagi
		</Button>{/if}
{/if}

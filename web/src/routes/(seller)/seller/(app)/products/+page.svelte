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
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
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
		loading = true;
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

<h1 class="text-2xl font-semibold">Produk</h1>

<a
	href={resolve('/(seller)/seller/(app)/products/new')}
	class="inline-flex min-h-button items-center justify-center rounded-button bg-accent px-4 font-semibold text-accent-fg hover:bg-accent/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
	data-testid="prd-add"
>
	Tambah produk
</a>

<form
	class="flex flex-col gap-2"
	onsubmit={(e) => {
		e.preventDefault();
		load();
	}}
>
	<Input id="prd-q" label="Cari nama" bind:value={q} data-testid="prd-search" />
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

{#if loading}
	<p>Memuat…</p>
{:else if rows.length === 0}
	<p data-testid="prd-empty">Belum ada produk.</p>
{:else}
	<ul class="flex flex-col gap-2">
		{#each rows as p (p.id)}
			<li
				class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card"
				data-testid="prd-item"
			>
				<label class="flex items-center gap-2 font-semibold" for="sel-{p.id}">
					<input id="sel-{p.id}" type="checkbox" bind:group={selected} value={p.id} />
					<a href={resolve('/(seller)/seller/(app)/products/[id]', { id: p.id })}>{p.name}</a>
				</label>
				<div class="flex items-center justify-between text-sm">
					<span>Rp {p.price.toLocaleString('id-ID')} / {p.unit}</span>
					<StatusBadge
						label={p.sold_out ? 'Habis' : p.status === 'ACTIVE' ? 'Aktif' : 'Nonaktif'}
						tone={p.sold_out ? 'danger' : p.status === 'ACTIVE' ? 'success' : 'warning'}
					/>
				</div>
				{#if p.moderation_flag}<p class="text-sm" data-testid="prd-moderation">
						Produk menunggu moderasi.
					</p>{/if}
				<div class="flex items-end gap-2">
					<Input
						id="stock-{p.id}"
						label="Stok ({fmt(p.stock)})"
						inputmode="decimal"
						bind:value={stockDraft[p.id]}
						data-testid="prd-stock-inline"
					/>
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

{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if error}<ErrorBanner message={error} />{/if}

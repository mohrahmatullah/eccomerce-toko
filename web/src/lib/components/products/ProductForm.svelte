<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		UNITS,
		publicCategories,
		uploadMedia,
		type CategoryNode,
		type Product,
		type ProductInput,
		type Unit
	} from '#lib/api/seller.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import { messageOf } from '#lib/errors.ts';
	import { productErrors } from '#lib/utils/validation.ts';

	interface Props {
		product?: Product;
		save: (b: ProductInput) => Promise<{ message?: string }>;
	}
	let { product, save }: Props = $props();

	// Nilai awal formulir diambil sekali dari `product` (halaman memasang ulang komponen bila produk berganti).
	const p0 = untrack(() => product);
	let name = $state(p0?.name ?? '');
	let description = $state(p0?.description ?? '');
	let categoryId = $state(p0?.category_id ?? '');
	let price = $state(p0 ? String(p0.price) : '');
	let unit = $state<string>(p0?.unit ?? 'pcs');
	let stock = $state(p0 ? String(p0.stock) : '0');
	let trackStock = $state(p0?.track_stock ?? true);
	let status = $state<string>(p0?.status ?? 'ACTIVE');
	let mediaIds = $state<string[]>(p0?.images.map((i) => i.media_id) ?? []);
	let categories = $state<Array<{ value: string; label: string }>>([]);
	let errors = $state<Record<string, string>>({});
	let error = $state('');
	let notice = $state('');
	let busy = $state(false);
	let uploading = $state(false);

	onMount(async () => {
		try {
			const tree: CategoryNode[] = await publicCategories();
			categories = tree.flatMap((c) =>
				c.children?.length
					? c.children.map((k) => ({ value: k.id, label: `${c.name} › ${k.name}` }))
					: [{ value: c.id, label: c.name }]
			);
			if (!categoryId && categories[0]) categoryId = categories[0].value;
		} catch (e) {
			error = messageOf(e);
		}
	});

	async function addPhoto(e: Event) {
		const f = (e.currentTarget as HTMLInputElement).files?.[0];
		if (!f) return;
		error = '';
		uploading = true;
		try {
			mediaIds = [...mediaIds, await uploadMedia(f, 'PRODUCT')];
		} catch (err) {
			error = messageOf(err);
		} finally {
			uploading = false;
		}
	}

	async function submit(e: Event) {
		e.preventDefault();
		error = notice = '';
		errors = productErrors({
			name,
			price: Number(price),
			stock: Number(stock),
			trackStock,
			photos: mediaIds.length
		});
		if (Object.keys(errors).length) return;
		busy = true;
		try {
			const r = await save({
				name: name.trim(),
				description: description.trim() || undefined,
				category_id: categoryId,
				price: Number(price),
				unit: unit as Unit,
				qty_step: 1,
				min_qty: 1,
				track_stock: trackStock,
				stock: Number(stock),
				status: status as 'ACTIVE' | 'INACTIVE',
				media_ids: mediaIds
			});
			if (r.message) notice = r.message;
			await goto(resolve('/(seller)/seller/(app)/products'));
		} catch (err) {
			error = messageOf(err);
		} finally {
			busy = false;
		}
	}
</script>

<form class="flex flex-col gap-3" onsubmit={submit}>
	<Input
		id="prd-name"
		label="Nama produk"
		bind:value={name}
		error={errors.name}
		data-testid="prd-name"
	/>
	<Textarea id="prd-desc" label="Deskripsi" bind:value={description} />
	<Select id="prd-category" label="Kategori" options={categories} bind:value={categoryId} />
	<Input
		id="prd-price"
		label="Harga (Rupiah)"
		inputmode="numeric"
		bind:value={price}
		error={errors.price}
		data-testid="prd-price"
	/>
	<Select
		id="prd-unit"
		label="Satuan"
		options={UNITS.map((u) => ({ value: u, label: u }))}
		bind:value={unit}
	/>
	<label class="flex items-center gap-2 text-sm" for="prd-track">
		<input id="prd-track" type="checkbox" bind:checked={trackStock} />
		Lacak stok
	</label>
	<Input
		id="prd-stock"
		label="Stok"
		inputmode="decimal"
		bind:value={stock}
		error={errors.stock}
		data-testid="prd-stock"
	/>
	<Select
		id="prd-status"
		label="Status"
		options={[
			{ value: 'ACTIVE', label: 'Aktif' },
			{ value: 'INACTIVE', label: 'Nonaktif' }
		]}
		bind:value={status}
	/>
	<label class="flex flex-col gap-1 text-sm font-medium" for="prd-photo">
		Foto produk ({mediaIds.length}/5)
		<input
			id="prd-photo"
			type="file"
			accept="image/jpeg,image/png,image/webp"
			disabled={uploading || mediaIds.length >= 5}
			onchange={addPhoto}
			data-testid="prd-photo"
		/>
		{#if errors.photos}<span class="text-danger">{errors.photos}</span>{/if}
	</label>
	{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
			{notice}
		</p>{/if}
	{#if error}<ErrorBanner message={error} />{/if}
	<Button type="submit" variant="cta" loading={busy || uploading} data-testid="prd-save">
		Simpan
	</Button>
</form>

<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { getProduct, updateProduct, type Product, type ProductInput } from '#lib/api/seller.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import ProductForm from '#lib/components/products/ProductForm.svelte';
	import { messageOf } from '#lib/errors.ts';

	let product = $state<Product | null>(null);
	let error = $state('');
	const id = page.params.id ?? '';

	onMount(async () => {
		try {
			product = await getProduct(id);
		} catch (e) {
			error = messageOf(e);
		}
	});
	const save = (b: ProductInput) => updateProduct(id, b);
</script>

<svelte:head><title>Ubah produk · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Ubah produk</h1>
{#if error}<ErrorBanner message={error} />{/if}
{#if product}<ProductForm {product} {save} />{/if}

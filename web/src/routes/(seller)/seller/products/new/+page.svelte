<script lang="ts">
	import { createProduct } from '#lib/api/seller.ts';
	import ProductForm from '#lib/components/products/ProductForm.svelte';
</script>

<svelte:head><title>Tambah produk · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Tambah produk</h1>
<ProductForm save={createProduct} />

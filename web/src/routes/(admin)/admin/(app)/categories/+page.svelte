<script lang="ts">
	import { onMount } from 'svelte';
	import {
		adminRole,
		canManageCategories,
		createCategory,
		deleteCategory,
		listCategories,
		updateCategory,
		type CategoryRow
	} from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let rows = $state<CategoryRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let notice = $state('');
	let denied = $state(false);
	let canEdit = $state(false);
	let name = $state('');
	let parentId = $state('');
	let prohibited = $state(false);

	const parents = $derived([
		{ value: '', label: 'Tanpa induk (level 1)' },
		...rows.filter((r) => !r.parent_id).map((r) => ({ value: r.id, label: r.name }))
	]);

	async function load() {
		error = '';
		try {
			rows = await listCategories();
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	async function act(fn: () => Promise<unknown>, done: string) {
		error = notice = '';
		try {
			await fn();
			notice = done;
			name = '';
			await load();
		} catch (e) {
			error = messageOf(e);
		}
	}

	onMount(() => {
		canEdit = canManageCategories(adminRole());
		return void load();
	});
</script>

<svelte:head><title>Kategori · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Kategori</h1>

{#if denied}
	<p role="alert" data-testid="denied">Anda tidak berhak mengakses halaman ini.</p>
{:else if loading}
	<Skeleton variant="card" lines={3} />
{:else}
	{#if canEdit}
		<form
			class="flex flex-col gap-2 rounded-card border border-border-admin bg-surface p-4"
			onsubmit={(e) => {
				e.preventDefault();
				act(
					() =>
						createCategory({
							name,
							parent_id: parentId || null,
							is_prohibited: prohibited
						}),
					'Kategori ditambahkan.'
				);
			}}
		>
			<Input id="cat-name" label="Nama kategori" bind:value={name} data-testid="cat-name" />
			<Select id="cat-parent" label="Induk" options={parents} bind:value={parentId} />
			<label class="flex items-center gap-2 text-sm" for="cat-prohibited">
				<input id="cat-prohibited" type="checkbox" bind:checked={prohibited} />
				Terlarang (produk ditolak)
			</label>
			<Button type="submit" data-testid="cat-add">Tambah kategori</Button>
		</form>
	{:else}
		<p data-testid="read-only">Anda hanya dapat melihat kategori.</p>
	{/if}

	<ul class="flex flex-col divide-y divide-border-admin" data-testid="cat-tree">
		{#each rows as r (r.id)}
			<li
				class="flex items-center justify-between gap-2 py-2 {r.parent_id ? 'pl-6' : ''}"
				data-testid="cat-row"
			>
				<span>{r.name} <span class="text-sm text-muted">({r.product_count})</span></span>
				<span class="flex items-center gap-2">
					{#if r.is_prohibited}<StatusBadge label="Terlarang" tone="danger" />{/if}
					<StatusBadge
						label={r.is_active ? 'Aktif' : 'Nonaktif'}
						tone={r.is_active ? 'success' : 'warning'}
					/>
					{#if canEdit}
						<Button
							type="button"
							variant="secondary"
							onclick={() =>
								act(
									() =>
										updateCategory(r.id, {
											name: r.name,
											parent_id: r.parent_id,
											sort_order: r.sort_order,
											is_active: !r.is_active,
											is_prohibited: r.is_prohibited
										}),
									'Kategori diperbarui.'
								)}
						>
							{r.is_active ? 'Nonaktifkan' : 'Aktifkan'}
						</Button>
						<Button
							type="button"
							variant="danger"
							disabled={r.product_count > 0}
							onclick={() => act(() => deleteCategory(r.id), 'Kategori dihapus.')}
						>
							Hapus
						</Button>
					{/if}
				</span>
			</li>
		{/each}
	</ul>
{/if}

{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}

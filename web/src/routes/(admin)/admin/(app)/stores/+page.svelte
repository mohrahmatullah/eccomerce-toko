<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listStores, type StoreRow, type StoreStatus } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const statusOptions = [
		{ value: '', label: 'Semua status' },
		{ value: 'PENDING_REVIEW', label: 'Menunggu tinjauan' },
		{ value: 'ACTIVE', label: 'Aktif' },
		{ value: 'REJECTED', label: 'Ditolak' },
		{ value: 'SUSPENDED', label: 'Ditangguhkan' }
	];
	const label: Record<StoreStatus, string> = {
		PENDING_REVIEW: 'Menunggu tinjauan',
		ACTIVE: 'Aktif',
		REJECTED: 'Ditolak',
		SUSPENDED: 'Ditangguhkan'
	};
	const tone = (s: StoreStatus) =>
		s === 'ACTIVE' ? 'success' : s === 'PENDING_REVIEW' ? 'warning' : 'danger';

	let filter = $state('PENDING_REVIEW');
	let rows = $state<StoreRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load() {
		loading = true;
		error = '';
		try {
			rows = await listStores((filter || undefined) as StoreStatus | undefined);
		} catch (err) {
			if (err instanceof ApiError && err.status === 403) denied = true;
			else error = messageOf(err);
		} finally {
			loading = false;
		}
	}
	onMount(load);
</script>

<svelte:head><title>Toko · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Toko</h1>

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	<div class="max-w-xs">
		<Select
			id="store-status"
			label="Status"
			options={statusOptions}
			bind:value={filter}
			onchange={load}
		/>
	</div>
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading}
		<p>Memuat…</p>
	{:else if rows.length === 0}
		<p data-testid="stores-empty">Tidak ada toko untuk status ini.</p>
	{:else}
		<ul class="divide-y divide-border rounded-card border border-border bg-surface">
			{#each rows as s (s.id)}
				<li class="flex items-center justify-between gap-4 p-3">
					<a
						class="font-semibold text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
						href={resolve('/(admin)/admin/(app)/stores/[id]', { id: s.id })}
					>
						{s.name}
					</a>
					<span class="flex items-center gap-4">
						{#if s.location_pending}<span class="text-sm">Lokasi menunggu persetujuan</span>{/if}
						<StatusBadge label={label[s.status]} tone={tone(s.status)} />
					</span>
				</li>
			{/each}
		</ul>
	{/if}
{/if}

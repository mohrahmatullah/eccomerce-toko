<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listBuyers, type BuyerRow } from '#lib/api/console.ts';
	import { buyerStatus } from '#lib/components/admin/buyerStatus.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let q = $state('');
	let rows = $state<BuyerRow[]>([]);
	let next = $state<string | null>(null);
	let loading = $state(true);
	let error = $state('');

	async function load(more = false) {
		loading = true;
		error = '';
		try {
			const r = await listBuyers(q.trim(), more ? (next ?? undefined) : undefined);
			rows = more ? [...rows, ...r.rows] : r.rows;
			next = r.next;
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(() => load());
	const stat = (b: BuyerRow) =>
		buyerStatus[b.status] ?? { label: b.status, tone: 'neutral' as const };
	const columns: Column<BuyerRow>[] = [
		{ key: 'name', label: 'Nama', value: (b) => b.full_name },
		{ key: 'phone', label: 'Nomor', value: (b) => b.phone_e164 ?? '-' },
		{ key: 'status', label: 'Status', custom: true, value: (b) => stat(b).label },
		{ key: 'done', label: 'Pesanan selesai', kind: 'number', value: (b) => b.completed_orders },
		{ key: 'strikes', label: 'Strike aktif', kind: 'number', value: (b) => b.active_strikes },
		{ key: 'open', label: 'Aksi', custom: true, value: () => '' }
	];
	const search = (e: SubmitEvent) => {
		e.preventDefault();
		return load();
	};
</script>

<svelte:head><title>Pembeli · Admin DariDanKe</title></svelte:head>

<PageHeader title="Pembeli" sub="Cari dan kelola akun pembeli" />
<form class="flex max-w-xl flex-wrap items-end gap-2" onsubmit={search} role="search">
	<div class="min-w-0 flex-1 basis-full sm:basis-0">
		<Input id="buyer-q" label="Cari nama atau nomor" bind:value={q} data-testid="buyer-search" />
	</div>
	<Button type="submit" data-testid="buyer-search-submit">Cari</Button>
</form>
<ResponsiveTable
	caption="Daftar pembeli"
	testid="admin-buyers"
	rowTestid="buyer-row"
	emptyTestid="buyers-empty"
	{columns}
	{rows}
	{loading}
	{error}
	onretry={() => load()}
	onmore={next ? () => load(true) : undefined}
	emptyTitle="Tidak ada pembeli yang cocok"
	emptyMessage="Periksa ejaan nama atau nomor."
>
	{#snippet cell(b, c)}
		{#if c.key === 'status'}
			<StatusBadge label={stat(b).label} tone={stat(b).tone} />
		{:else}
			{@render open(b)}
		{/if}
	{/snippet}
	{#snippet card(b)}
		<div class="flex items-center justify-between gap-3">
			<span class="font-semibold">{b.full_name}</span>
			<StatusBadge label={stat(b).label} tone={stat(b).tone} />
		</div>
		<p class="text-sm tabular-nums text-muted">{b.phone_e164 ?? '-'}</p>
		<div class="mt-1 flex items-center justify-between gap-3 text-sm">
			<span class="tabular-nums">{b.completed_orders} selesai · {b.active_strikes} strike</span>
			{@render open(b)}
		</div>
	{/snippet}
</ResponsiveTable>

{#snippet open(b: BuyerRow)}
	<a
		class="inline-flex min-h-touch items-center text-sm text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(admin)/admin/(app)/buyers/[id]', { id: b.id })}
		data-testid="buyer-open"
	>
		Buka
	</a>
{/snippet}

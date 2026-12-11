<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listBuyers, type BuyerRow } from '#lib/api/console.ts';
	import { buyerStatus } from '#lib/components/admin/buyerStatus.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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
	const search = (e: SubmitEvent) => {
		e.preventDefault();
		return load();
	};
</script>

<svelte:head><title>Pembeli · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Pembeli</h1>
<form class="flex max-w-xl items-end gap-2" onsubmit={search} role="search">
	<div class="flex-1">
		<Input id="buyer-q" label="Cari nama atau nomor" bind:value={q} data-testid="buyer-search" />
	</div>
	<Button type="submit" data-testid="buyer-search-submit">Cari</Button>
</form>
{#if error}<ErrorBanner message={error} />{/if}
{#if loading && rows.length === 0}
	<p>Memuat…</p>
{:else if rows.length === 0}
	<p data-testid="buyers-empty">Tidak ada pembeli yang cocok.</p>
{:else}
	<Table caption="Daftar pembeli" testid="admin-buyers">
		{#snippet head()}
			<th class="px-3">Nama</th><th class="px-3">Nomor</th><th class="px-3">Status</th>
			<th class="px-3 text-right">Pesanan selesai</th><th class="px-3 text-right">Strike aktif</th>
			<th class="px-3"><span class="sr-only">Aksi</span></th>
		{/snippet}
		{#each rows as b (b.id)}
			{@const st = buyerStatus[b.status] ?? { label: b.status, tone: 'neutral' as const }}
			<tr data-testid="buyer-row">
				<td class="px-3">{b.full_name}</td>
				<td class="px-3 tabular-nums">{b.phone_e164 ?? '-'}</td>
				<td class="px-3"><StatusBadge label={st.label} tone={st.tone} /></td>
				<td class="px-3 text-right tabular-nums">{b.completed_orders}</td>
				<td class="px-3 text-right tabular-nums">{b.active_strikes}</td>
				<td class="px-3">
					<a
						class="text-sm text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
						href={resolve('/(admin)/admin/(app)/buyers/[id]', { id: b.id })}
						data-testid="buyer-open"
					>
						Buka
					</a>
				</td>
			</tr>
		{/each}
	</Table>
	{#if next}
		<div>
			<Button variant="secondary" {loading} onclick={() => load(true)} data-testid="buyers-more">
				Muat lebih banyak
			</Button>
		</div>
	{/if}
{/if}

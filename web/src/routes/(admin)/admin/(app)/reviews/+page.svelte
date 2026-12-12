<script lang="ts">
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { hideReview, listAdminReviews, unhideReview, type ReviewRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const filters = [
		{ value: '', label: 'Semua ulasan' },
		{ value: 'false', label: 'Tampil' },
		{ value: 'true', label: 'Tersembunyi' }
	];
	let hidden = $state('');
	let rows = $state<ReviewRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);
	/** Baris yang sedang meminta alasan sebelum disembunyikan. */
	let confirming = $state<string | null>(null);
	let reason = $state('');
	let busy = $state(false);

	async function load() {
		loading = rows.length === 0;
		error = '';
		try {
			rows = (
				await listAdminReviews({
					storeId: page.url.searchParams.get('store_id') ?? undefined,
					hidden: hidden === '' ? undefined : hidden === 'true'
				})
			).rows;
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<ReviewRow>[] = [
		{ key: 'store', label: 'Toko', value: (r) => r.store_name },
		{ key: 'buyer', label: 'Pembeli', value: (r) => r.buyer_name },
		{ key: 'rating', label: 'Rating', custom: true, value: (r) => r.rating },
		{ key: 'comment', label: 'Komentar', value: (r) => r.comment ?? '-' },
		{
			key: 'status',
			label: 'Status',
			custom: true,
			value: (r) => (r.is_hidden ? 'Tersembunyi' : 'Tampil')
		},
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];

	async function act(row: ReviewRow, hide: boolean) {
		busy = true;
		error = '';
		try {
			if (hide) await hideReview(row.id, reason.trim() || undefined);
			else await unhideReview(row.id);
			confirming = null;
			reason = '';
			await load();
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head><title>Ulasan · Admin DariDanKe</title></svelte:head>

<PageHeader title="Ulasan" sub="Moderasi ulasan pembeli" />

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<div class="max-w-xs">
		<Select id="f-hidden" label="Tampilan" options={filters} bind:value={hidden} onchange={load} />
	</div>
	<ResponsiveTable
		caption="Daftar ulasan"
		testid="admin-reviews"
		rowTestid="review-row"
		emptyTestid="reviews-empty"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Belum ada ulasan"
		emptyMessage="Ubah tampilan untuk melihat ulasan lain."
	>
		{#snippet cell(r, c)}
			{#if c.key === 'rating'}
				<span class="tabular-nums">{r.rating} / 5</span>
			{:else if c.key === 'status'}
				{@render status(r)}
			{:else}
				{@render actions(r)}
			{/if}
		{/snippet}
		{#snippet card(r)}
			<div class="flex items-center justify-between gap-3">
				<span class="font-semibold">{r.store_name}</span>
				{@render status(r)}
			</div>
			<p class="text-sm text-muted">
				{r.buyer_name} · <span class="tabular-nums">{r.rating} / 5</span>
			</p>
			<p class="mt-1 text-sm [overflow-wrap:anywhere]">{r.comment ?? '-'}</p>
			<div class="mt-2">{@render actions(r)}</div>
		{/snippet}
	</ResponsiveTable>
{/if}

{#snippet status(r: ReviewRow)}
	<StatusBadge
		label={r.is_hidden ? 'Tersembunyi' : 'Tampil'}
		tone={r.is_hidden ? 'neutral' : 'success'}
		testid="review-status"
	/>
{/snippet}

{#snippet actions(r: ReviewRow)}
	{#if r.is_hidden}
		<Button
			variant="secondary"
			disabled={busy}
			onclick={() => act(r, false)}
			data-testid="review-unhide"
		>
			Tampilkan
		</Button>
	{:else if confirming === r.id}
		<div class="flex flex-wrap items-end gap-2">
			<Input id="reason-{r.id}" label="Alasan (opsional)" bind:value={reason} maxlength={300} />
			<Button
				variant="danger"
				disabled={busy}
				onclick={() => act(r, true)}
				data-testid="review-hide-confirm"
			>
				Konfirmasi
			</Button>
		</div>
	{:else}
		<Button variant="secondary" onclick={() => (confirming = r.id)} data-testid="review-hide">
			Sembunyikan
		</Button>
	{/if}
{/snippet}

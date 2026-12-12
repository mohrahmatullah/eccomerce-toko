<script lang="ts">
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { hideReview, listAdminReviews, unhideReview, type ReviewRow } from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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
		loading = true;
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

<h1 class="text-2xl font-semibold">Ulasan</h1>

{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<div class="max-w-xs">
		<Select id="f-hidden" label="Tampilan" options={filters} bind:value={hidden} onchange={load} />
	</div>
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading}
		<p>Memuat…</p>
	{:else if rows.length === 0}
		<p data-testid="reviews-empty">Belum ada ulasan.</p>
	{:else}
		<Table caption="Daftar ulasan" testid="admin-reviews">
			{#snippet head()}
				<th class="px-3">Toko</th><th class="px-3">Pembeli</th><th class="px-3">Rating</th>
				<th class="px-3">Komentar</th><th class="px-3">Status</th><th class="px-3">Aksi</th>
			{/snippet}
			{#each rows as r (r.id)}
				<tr data-testid="review-row">
					<td class="px-3">{r.store_name}</td>
					<td class="px-3">{r.buyer_name}</td>
					<td class="px-3 tabular-nums">{r.rating} / 5</td>
					<td class="px-3">{r.comment ?? '-'}</td>
					<td class="px-3">
						<StatusBadge
							label={r.is_hidden ? 'Tersembunyi' : 'Tampil'}
							tone={r.is_hidden ? 'neutral' : 'success'}
							testid="review-status"
						/>
					</td>
					<td class="px-3">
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
							<div class="flex items-end gap-2">
								<Input
									id="reason-{r.id}"
									label="Alasan (opsional)"
									bind:value={reason}
									maxlength={300}
								/>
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
							<Button
								variant="secondary"
								onclick={() => (confirming = r.id)}
								data-testid="review-hide"
							>
								Sembunyikan
							</Button>
						{/if}
					</td>
				</tr>
			{/each}
		</Table>
	{/if}
{/if}

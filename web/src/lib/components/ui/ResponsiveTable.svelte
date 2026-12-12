<script lang="ts" generics="Row extends { id: string | number }">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import EmptyState from './EmptyState.svelte';
	import ErrorState from './ErrorState.svelte';
	import Skeleton from './Skeleton.svelte';
	import StatusBadge from './StatusBadge.svelte';
	import type { Column } from './dataTable.ts';

	interface Props {
		caption: string;
		columns: Column<Row>[];
		rows: Row[];
		/** Isi satu kartu pada layar sempit (< 768 px). */
		card: Snippet<[Row]>;
		/** Sel kustom untuk kolom ber-`custom: true`. */
		cell?: Snippet<[Row, Column<Row>]>;
		testid?: string;
		/** Testid tiap baris/kartu (default `dt-row`; kartu hanya bila diisi). */
		rowTestid?: string;
		/** Atribut tambahan tiap baris/kartu, mis. `data-email` untuk E2E. */
		rowAttrs?: (row: Row) => Record<string, string>;
		/** Tombol "Muat lebih banyak" (paginasi kursor dari server). */
		onmore?: () => void;
		moreLabel?: string;
		selectable?: boolean;
		selected?: string[];
		pageSize?: number;
		/** Sekarang (ms) untuk kolom `remaining`; disuntik agar tes deterministik. */
		now?: number;
		loading?: boolean;
		error?: string;
		onretry?: () => void;
		emptyTitle?: string;
		emptyTestid?: string;
		errorTestid?: string;
		emptyMessage?: string;
		empty?: Snippet;
	}
	let {
		caption,
		columns,
		rows,
		card,
		cell,
		testid,
		rowTestid = 'dt-row',
		rowAttrs,
		onmore,
		moreLabel = 'Muat lebih banyak',
		selectable = false,
		selected = $bindable([]),
		pageSize = 25,
		now = Date.now(),
		loading = false,
		error = '',
		onretry,
		emptyTitle = 'Tidak ada data',
		emptyTestid = 'empty-state',
		errorTestid = 'error-state',
		emptyMessage,
		empty
	}: Props = $props();

	// Tabel mulai 768 px (md); di bawahnya kartu. Hanya satu cabang dirender (tanpa data-testid ganda).
	const wide = new MediaQuery('min-width: 768px', true);

	let sortKey = $state<string | null>(null);
	let dir = $state<1 | -1>(1);
	let page = $state(0);

	const sorted = $derived.by(() => {
		const col = columns.find((c) => c.key === sortKey);
		if (!col) return rows;
		return [...rows].sort((a, b) => {
			const x = col.value(a);
			const y = col.value(b);
			return (
				(typeof x === 'number' && typeof y === 'number'
					? x - y
					: String(x).localeCompare(String(y))) * dir
			);
		});
	});
	const pages = $derived(Math.max(1, Math.ceil(sorted.length / pageSize)));
	const visible = $derived(sorted.slice(page * pageSize, (page + 1) * pageSize));

	function sort(c: Column<Row>) {
		if (!c.sortable) return;
		if (sortKey === c.key) dir = dir === 1 ? -1 : 1;
		else {
			sortKey = c.key;
			dir = 1;
		}
		page = 0;
	}
	const toggle = (id: string) =>
		(selected = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id]);
	const allChecked = $derived(
		visible.length > 0 && visible.every((r) => selected.includes(String(r.id)))
	);
	const toggleAll = () =>
		(selected = allChecked
			? selected.filter((id) => !visible.some((r) => String(r.id) === id))
			: [...new Set([...selected, ...visible.map((r) => String(r.id))])]);

	const num = (n: number) => new Intl.NumberFormat('id-ID').format(n);
	function remaining(ts: number): string {
		const left = Math.floor((ts - now) / 1000);
		if (left <= 0) return 'Terlewat';
		const h = Math.floor(left / 3600);
		const m = Math.floor((left % 3600) / 60);
		return h > 0 ? `${h} j ${m} m` : `${m} m`;
	}
	const moreBtn =
		'inline-flex min-h-button items-center rounded-button border border-border bg-surface px-4 font-semibold hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const pagerBtn =
		'inline-flex min-h-touch min-w-touch items-center justify-center rounded-button px-3 hover:bg-surface-admin focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50';
</script>

<div class="flex flex-col gap-3" data-testid={testid}>
	{#if error}<ErrorState message={error} {onretry} testid={errorTestid} />{/if}
	{#if loading && rows.length === 0}
		<Skeleton lines={5} variant={wide.current ? 'row' : 'card'} />
	{:else if rows.length === 0}
		{#if !error}
			{#if empty}{@render empty()}{:else}<EmptyState
					title={emptyTitle}
					message={emptyMessage}
					testid={emptyTestid}
				/>{/if}
		{/if}
	{:else if wide.current}
		<div class="overflow-x-auto rounded-card border border-border-admin bg-surface">
			<table class="w-full border-collapse text-left text-sm">
				<caption class="sr-only">{caption}</caption>
				<thead class="sticky top-0 bg-surface-admin text-muted" data-testid="dt-head">
					<tr class="h-table-head border-b border-border-admin">
						{#if selectable}
							<th class="w-11 px-1">
								<label class="inline-flex size-11 items-center justify-center">
									<input
										type="checkbox"
										aria-label="Pilih semua"
										checked={allChecked}
										onchange={toggleAll}
									/>
								</label>
							</th>
						{/if}
						{#each columns as c (c.key)}
							<th
								class="px-3 {c.kind === 'number' ? 'text-right' : ''}"
								aria-sort={sortKey === c.key ? (dir === 1 ? 'ascending' : 'descending') : undefined}
							>
								{#if c.sortable}
									<button
										type="button"
										class="inline-flex min-h-touch items-center font-semibold hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
										onclick={() => sort(c)}
										data-testid="sort-{c.key}"
									>
										{c.label}
									</button>
								{:else}
									{c.label}
								{/if}
							</th>
						{/each}
					</tr>
				</thead>
				<tbody class="[&>tr]:h-row [&>tr]:border-b [&>tr]:border-border-admin">
					{#each visible as r (r.id)}
						<tr data-testid={rowTestid} {...rowAttrs?.(r)}>
							{#if selectable}
								<td class="px-1">
									<label class="inline-flex size-11 items-center justify-center">
										<input
											type="checkbox"
											aria-label="Pilih baris"
											checked={selected.includes(String(r.id))}
											onchange={() => toggle(String(r.id))}
										/>
									</label>
								</td>
							{/if}
							{#each columns as c (c.key)}
								<td class="px-3 {c.kind === 'number' ? 'text-right tabular-nums' : ''}">
									{#if c.custom && cell}
										{@render cell(r, c)}
									{:else if c.kind === 'status'}
										<StatusBadge label={String(c.value(r))} tone={c.tone?.(r) ?? 'neutral'} />
									{:else if c.kind === 'number'}
										{num(Number(c.value(r)))}
									{:else if c.kind === 'remaining'}
										<span class="tabular-nums" data-testid="dt-remaining">
											{remaining(Number(c.value(r)))}
										</span>
									{:else}
										{c.value(r)}
									{/if}
								</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}
		<ul class="flex flex-col gap-3" data-testid="rt-cards" aria-label={caption}>
			{#each visible as r (r.id)}
				<li
					class="min-w-0 rounded-card border border-border-admin bg-surface p-3"
					data-testid={rowTestid}
					{...rowAttrs?.(r)}
				>
					{@render card(r)}
				</li>
			{/each}
		</ul>
	{/if}
	{#if onmore}
		<div>
			<button type="button" class={moreBtn} onclick={onmore} data-testid="dt-more">
				{moreLabel}
			</button>
		</div>
	{/if}
	{#if pages > 1 && rows.length > 0}
		<div class="flex items-center justify-between text-sm">
			<span data-testid="dt-page" class="text-muted">Halaman {page + 1} dari {pages}</span>
			<div class="flex gap-2">
				<button
					type="button"
					class={pagerBtn}
					disabled={page === 0}
					onclick={() => page--}
					data-testid="dt-prev"
				>
					Sebelumnya
				</button>
				<button
					type="button"
					class={pagerBtn}
					disabled={page >= pages - 1}
					onclick={() => page++}
					data-testid="dt-next"
				>
					Berikutnya
				</button>
			</div>
		</div>
	{/if}
</div>

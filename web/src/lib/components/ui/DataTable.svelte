<script lang="ts" generics="Row extends { id: string }">
	import StatusBadge from './StatusBadge.svelte';
	import type { Column } from './dataTable.ts';

	interface Props {
		caption: string;
		columns: Column<Row>[];
		rows: Row[];
		testid?: string;
		selectable?: boolean;
		selected?: string[];
		pageSize?: number;
		/** Sekarang (ms) untuk kolom `remaining`; disuntik agar tes deterministik. */
		now?: number;
	}
	let {
		caption,
		columns,
		rows,
		testid,
		selectable = false,
		selected = $bindable([]),
		pageSize = 25,
		now = Date.now()
	}: Props = $props();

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
	const allChecked = $derived(visible.length > 0 && visible.every((r) => selected.includes(r.id)));
	const toggleAll = () =>
		(selected = allChecked
			? selected.filter((id) => !visible.some((r) => r.id === id))
			: [...new Set([...selected, ...visible.map((r) => r.id)])]);

	const num = (n: number) => new Intl.NumberFormat('id-ID').format(n);
	function remaining(ts: number): string {
		const left = Math.floor((ts - now) / 1000);
		if (left <= 0) return 'Terlewat';
		const h = Math.floor(left / 3600);
		const m = Math.floor((left % 3600) / 60);
		return h > 0 ? `${h} j ${m} m` : `${m} m`;
	}
</script>

<div
	class="overflow-x-auto rounded-card border border-border-admin bg-surface"
	data-testid={testid}
>
	<table class="w-full min-w-[48rem] border-collapse text-left text-sm">
		<caption class="sr-only">{caption}</caption>
		<thead class="sticky top-0 bg-surface-admin text-muted" data-testid="dt-head">
			<tr class="h-10 border-b border-border-admin">
				{#if selectable}
					<th class="w-10 px-3">
						<input
							type="checkbox"
							aria-label="Pilih semua"
							checked={allChecked}
							onchange={toggleAll}
						/>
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
								class="font-semibold hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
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
		<tbody class="[&>tr]:h-[3.25rem] [&>tr]:border-b [&>tr]:border-border-admin">
			{#each visible as r (r.id)}
				<tr data-testid="dt-row">
					{#if selectable}
						<td class="px-3">
							<input
								type="checkbox"
								aria-label="Pilih baris"
								checked={selected.includes(r.id)}
								onchange={() => toggle(r.id)}
							/>
						</td>
					{/if}
					{#each columns as c (c.key)}
						<td class="px-3 {c.kind === 'number' ? 'text-right tabular-nums' : ''}">
							{#if c.kind === 'status'}
								<StatusBadge label={String(c.value(r))} tone={c.tone?.(r) ?? 'neutral'} />
							{:else if c.kind === 'number'}
								{num(Number(c.value(r)))}
							{:else if c.kind === 'remaining'}
								<span data-testid="dt-remaining">{remaining(Number(c.value(r)))}</span>
							{:else}
								{c.value(r)}
							{/if}
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
	{#if pages > 1}
		<div class="flex items-center justify-between border-t border-border-admin px-3 py-2 text-sm">
			<span data-testid="dt-page">Halaman {page + 1} dari {pages}</span>
			<div class="flex gap-2">
				<button
					type="button"
					class="rounded-button px-3 py-1 hover:bg-surface-admin focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
					disabled={page === 0}
					onclick={() => page--}
					data-testid="dt-prev"
				>
					Sebelumnya
				</button>
				<button
					type="button"
					class="rounded-button px-3 py-1 hover:bg-surface-admin focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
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

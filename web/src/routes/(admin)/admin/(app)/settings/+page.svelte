<script lang="ts">
	import { onMount } from 'svelte';
	import {
		dateTime,
		formatSettingValue,
		listSettings,
		needsReauth,
		parseSettingInput,
		rollbackSetting,
		saveSetting,
		settingHistory,
		type SettingHistory,
		type SettingItem,
		type SettingRule
	} from '#lib/api/console.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ReauthModal from '#lib/components/admin/ReauthModal.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import { messageOf } from '#lib/errors.ts';

	let items = $state<SettingItem[]>([]);
	let filter = $state('');
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);
	let editing = $state<string | null>(null);
	let draft = $state('');
	let fieldError = $state('');
	let history = $state<{ key: string; rows: SettingHistory[] } | null>(null);
	let busy = $state(false);
	let reauthFor = $state<(() => Promise<void>) | null>(null);

	const shown = $derived(
		items.filter((i) =>
			`${i.key} ${i.description ?? ''}`.toLowerCase().includes(filter.trim().toLowerCase())
		)
	);

	async function load() {
		error = '';
		try {
			items = await listSettings();
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<SettingItem & { id: string }>[] = [
		{ key: 'key', label: 'Kunci', custom: true, value: (i) => i.key },
		{ key: 'value', label: 'Nilai', custom: true, value: (i) => formatSettingValue(i.value) },
		{ key: 'updated', label: 'Diubah', custom: true, value: (i) => i.updated_at },
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];

	const hint = (r: SettingRule | null) =>
		r?.type === 'int'
			? `Bilangan bulat ${r.min}${r.max === null ? ' ke atas' : ` sampai ${r.max}`}`
			: r?.type === 'enum'
				? `Salah satu: ${r.values.join(', ')}`
				: r?.type === 'bool'
					? 'true atau false'
					: r?.type === 'text'
						? `Teks ${r.min}-${r.max} karakter`
						: (r?.type ?? '');

	function edit(i: SettingItem) {
		editing = i.key;
		draft = formatSettingValue(i.value);
		fieldError = '';
		error = '';
	}

	/** Jalankan aksi sensitif; bila API minta re-auth, tampilkan modal lalu ulangi aksi yang sama. */
	async function guarded(action: () => Promise<void>) {
		busy = true;
		error = '';
		try {
			await action();
		} catch (e) {
			if (needsReauth(e)) reauthFor = action;
			else error = messageOf(e);
		} finally {
			busy = false;
		}
	}

	async function afterVerified() {
		const action = reauthFor;
		reauthFor = null;
		if (action) await guarded(action);
	}

	function save(i: SettingItem) {
		fieldError = '';
		let value: unknown;
		try {
			value = parseSettingInput(draft, i.rule);
		} catch (e) {
			fieldError = (e as Error).message;
			return;
		}
		return guarded(async () => {
			try {
				const r = await saveSetting(i.key, value, i.updated_at);
				items = items.map((x) =>
					x.key === i.key ? { ...x, value: r.value, updated_at: r.updated_at } : x
				);
				editing = null;
				if (history?.key === i.key) await showHistory(i.key);
			} catch (e) {
				if (e instanceof ApiError && e.code === 'VALIDATION_ERROR') {
					fieldError = e.message;
					return;
				}
				throw e;
			}
		});
	}

	async function showHistory(key: string) {
		try {
			history = { key, rows: await settingHistory(key) };
		} catch (e) {
			error = messageOf(e);
		}
	}

	function rollback(key: string) {
		return guarded(async () => {
			const r = await rollbackSetting(key);
			items = items.map((x) =>
				x.key === key ? { ...x, value: r.value, updated_at: r.updated_at } : x
			);
			await showHistory(key);
		});
	}
</script>

<svelte:head><title>Pengaturan · Admin DariDanKe</title></svelte:head>

<PageHeader
	title="Pengaturan global"
	sub="Batas dan ambang sistem; setiap ubahan tercatat di riwayat"
/>
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<div class="max-w-md">
		<Input
			id="setting-filter"
			label="Cari pengaturan"
			bind:value={filter}
			data-testid="setting-filter"
		/>
	</div>
	<ResponsiveTable
		caption="Pengaturan global"
		testid="admin-settings"
		rowTestid="setting-row"
		rowAttrs={(i) => ({ 'data-key': i.key })}
		{columns}
		rows={shown.map((i) => ({ ...i, id: i.key }))}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Tidak ada pengaturan yang cocok"
		emptyMessage="Periksa kata kunci pencarian."
		pageSize={50}
	>
		{#snippet cell(i, c)}
			{#if c.key === 'key'}
				{@render keyCell(i)}
			{:else if c.key === 'value'}
				{@render valueCell(i)}
			{:else if c.key === 'updated'}
				<span class="text-sm tabular-nums text-muted">{dateTime(i.updated_at)}</span>
			{:else}
				{@render actions(i)}
			{/if}
		{/snippet}
		{#snippet card(i)}
			{@render keyCell(i)}
			<div class="mt-1 tabular-nums">{@render valueCell(i)}</div>
			<p class="text-xs tabular-nums text-muted">Diubah {dateTime(i.updated_at)}</p>
			<div class="mt-2">{@render actions(i)}</div>
		{/snippet}
	</ResponsiveTable>

	{#if history}
		<section
			class="flex flex-col gap-2 rounded-card border border-border-admin bg-surface p-4"
			aria-label="Riwayat {history.key}"
			data-testid="history-panel"
		>
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold">Riwayat {history.key}</h2>
				<Button
					variant="secondary"
					disabled={busy || history.rows.length === 0}
					onclick={() => rollback(history!.key)}
					data-testid="setting-rollback"
				>
					Rollback
				</Button>
			</div>
			{#if history.rows.length === 0}
				<p class="text-sm text-muted" data-testid="history-empty">Belum pernah diubah.</p>
			{:else}
				<ul class="text-sm">
					{#each history.rows as h (h.id)}
						<li data-testid="history-row" class="tabular-nums">
							{dateTime(h.changed_at)}: {formatSettingValue(h.old_value)} → {formatSettingValue(
								h.new_value
							)}
						</li>
					{/each}
				</ul>
			{/if}
		</section>
	{/if}
{/if}

{#snippet keyCell(i: SettingItem)}
	<span>
		<span class="font-medium [overflow-wrap:anywhere]">{i.key}</span>
		{#if i.description}<span class="block text-xs text-muted">{i.description}</span>{/if}
	</span>
{/snippet}

{#snippet valueCell(i: SettingItem)}
	{#if editing === i.key}
		<div class="flex flex-col gap-1">
			<Input
				id="edit-{i.key}"
				label="Nilai {i.key}"
				bind:value={draft}
				error={fieldError || undefined}
				data-testid="setting-input"
			/>
			<span class="text-xs text-muted">{hint(i.rule)}</span>
		</div>
	{:else}
		<span data-testid="setting-value">{formatSettingValue(i.value)}</span>
	{/if}
{/snippet}

{#snippet actions(i: SettingItem)}
	<div class="flex flex-wrap gap-2">
		{#if editing === i.key}
			<Button loading={busy} onclick={() => save(i)} data-testid="setting-save">Simpan</Button>
			<Button variant="secondary" onclick={() => (editing = null)}>Batal</Button>
		{:else}
			<Button variant="secondary" onclick={() => edit(i)} data-testid="setting-edit">Ubah</Button>
			<Button variant="secondary" onclick={() => showHistory(i.key)} data-testid="setting-history">
				Riwayat
			</Button>
		{/if}
	</div>
{/snippet}

{#if reauthFor}
	<ReauthModal onverified={afterVerified} oncancel={() => (reauthFor = null)} />
{/if}

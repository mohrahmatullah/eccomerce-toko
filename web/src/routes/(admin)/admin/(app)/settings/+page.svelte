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
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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

<h1 class="text-2xl font-semibold">Pengaturan global</h1>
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
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading}
		<p>Memuat…</p>
	{:else}
		<Table caption="Pengaturan global" testid="admin-settings">
			{#snippet head()}
				<th class="px-3">Kunci</th><th class="px-3">Nilai</th><th class="px-3">Diubah</th>
				<th class="px-3"><span class="sr-only">Aksi</span></th>
			{/snippet}
			{#each shown as i (i.key)}
				<tr data-testid="setting-row" data-key={i.key}>
					<td class="px-3">
						<span class="font-medium">{i.key}</span>
						{#if i.description}<span class="block text-xs text-muted">{i.description}</span>{/if}
					</td>
					<td class="px-3 tabular-nums">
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
					</td>
					<td class="px-3 text-sm text-muted">{dateTime(i.updated_at)}</td>
					<td class="px-3">
						<div class="flex flex-wrap gap-2">
							{#if editing === i.key}
								<Button loading={busy} onclick={() => save(i)} data-testid="setting-save">
									Simpan
								</Button>
								<Button variant="secondary" onclick={() => (editing = null)}>Batal</Button>
							{:else}
								<Button variant="secondary" onclick={() => edit(i)} data-testid="setting-edit">
									Ubah
								</Button>
								<Button
									variant="secondary"
									onclick={() => showHistory(i.key)}
									data-testid="setting-history"
								>
									Riwayat
								</Button>
							{/if}
						</div>
					</td>
				</tr>
				{#if history?.key === i.key}
					<tr data-testid="history-panel">
						<td colspan="4" class="px-3 py-3">
							<div class="flex flex-col gap-2">
								<div class="flex items-center justify-between">
									<h2 class="text-sm font-semibold">Riwayat {i.key}</h2>
									<Button
										variant="secondary"
										disabled={busy || history.rows.length === 0}
										onclick={() => rollback(i.key)}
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
							</div>
						</td>
					</tr>
				{/if}
			{/each}
		</Table>
	{/if}
{/if}

{#if reauthFor}
	<ReauthModal onverified={afterVerified} oncancel={() => (reauthFor = null)} />
{/if}

<script lang="ts">
	import { onMount } from 'svelte';
	import {
		adminRole,
		isTemplateRoleDenied,
		listWaTemplates,
		renderPreview,
		saveWaTemplate,
		testWaTemplate,
		type WaCategory,
		type WaTemplate,
		type WaVariable
	} from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	const DENIED = 'Anda tidak berhak mengakses halaman ini.';
	const categoryOptions = [
		{ value: 'UTILITY', label: 'Utilitas' },
		{ value: 'AUTHENTICATION', label: 'Autentikasi' },
		{ value: 'MARKETING', label: 'Pemasaran' }
	];

	let denied = $state(false);
	let loading = $state(true);
	let error = $state('');
	let notice = $state('');
	let templates = $state<WaTemplate[]>([]);

	// Editor (satu templat sekali ubah).
	let editing = $state<string | null>(null);
	let body = $state('');
	let variables = $state<WaVariable[]>([]);
	let category = $state<string>('UTILITY');
	let language = $state('');
	let active = $state(true);
	let saving = $state(false);
	let editorError = $state('');
	let testing = $state<string | null>(null);

	const statusTone = (s: string) =>
		s === 'APPROVED' ? 'success' : s === 'REJECTED' ? 'danger' : 'warning';

	function open(t: WaTemplate) {
		editing = t.name;
		body = t.body_preview;
		variables = t.variables.map((v) => ({ ...v }));
		category = t.category;
		language = t.language;
		active = t.is_active;
		editorError = '';
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		editorError = '';
		saving = true;
		try {
			const updated = await saveWaTemplate(editing, {
				body_preview: body,
				variables,
				category: category as WaCategory,
				language,
				is_active: active
			});
			templates = templates.map((t) => (t.name === updated.name ? updated : t));
			editing = null;
			notice = 'Templat disimpan.';
		} catch (err) {
			editorError = messageOf(err);
		} finally {
			saving = false;
		}
	}

	async function sendTest(name: string) {
		error = '';
		notice = '';
		testing = name;
		try {
			notice = (await testWaTemplate(name)).message;
		} catch (err) {
			error = messageOf(err);
		} finally {
			testing = null;
		}
	}

	async function load() {
		error = '';
		try {
			templates = await listWaTemplates();
		} catch (err) {
			if (err instanceof ApiError && err.status === 403) denied = true;
			else error = messageOf(err);
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		if (isTemplateRoleDenied(adminRole())) {
			denied = true;
			loading = false;
			return;
		}
		void load();
	});

	const columns: Column<WaTemplate & { id: string }>[] = [
		{ key: 'name', label: 'Nama', custom: true, value: (t) => t.name },
		{ key: 'category', label: 'Kategori', value: (t) => t.category },
		{ key: 'preview', label: 'Pratinjau', custom: true, value: (t) => t.body_preview },
		{ key: 'meta', label: 'Status Meta', custom: true, value: (t) => t.meta_status },
		{
			key: 'active',
			label: 'Aktif',
			custom: true,
			value: (t) => (t.is_active ? 'Aktif' : 'Nonaktif')
		},
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];
</script>

<svelte:head><title>Templat WhatsApp · Admin DariDanKe</title></svelte:head>

<PageHeader title="Templat WhatsApp" sub="Ubah isi dan uji kirim templat pesan" />

{#if denied}
	<div
		role="alert"
		class="rounded-button bg-danger-soft px-3 py-2 text-sm text-danger"
		data-testid="denied"
	>
		{DENIED}
	</div>
{:else}
	{#if notice}
		<div
			role="status"
			class="rounded-button bg-success-soft px-3 py-2 text-sm text-foreground"
			data-testid="tpl-notice"
		>
			{notice}
		</div>
	{/if}

	<ResponsiveTable
		caption="Templat WhatsApp"
		testid="tpl-table"
		errorTestid="tpl-error"
		{columns}
		rows={templates.map((t) => ({ ...t, id: t.name }))}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Belum ada templat"
	>
		{#snippet cell(t, c)}
			{#if c.key === 'name'}
				<span class="font-medium">{t.name} <span class="text-muted">({t.language})</span></span>
			{:else if c.key === 'preview'}
				<span data-testid="tpl-preview-{t.name}">{renderPreview(t.body_preview, t.variables)}</span>
			{:else if c.key === 'meta'}
				{@render metaBadge(t)}
			{:else if c.key === 'active'}
				{@render activeBadge(t)}
			{:else}
				{@render actions(t)}
			{/if}
		{/snippet}
		{#snippet card(t)}
			<div class="flex items-center justify-between gap-3">
				<span class="font-medium">{t.name} <span class="text-muted">({t.language})</span></span>
				{@render activeBadge(t)}
			</div>
			<p class="text-sm text-muted">{t.category}</p>
			<p class="mt-1 text-sm [overflow-wrap:anywhere]" data-testid="tpl-preview-{t.name}">
				{renderPreview(t.body_preview, t.variables)}
			</p>
			<div class="mt-2 flex flex-wrap items-center gap-2">
				{@render metaBadge(t)}
				{@render actions(t)}
			</div>
		{/snippet}
	</ResponsiveTable>

	{#if editing}
		<form
			class="flex flex-col gap-4 rounded-card border border-border-admin bg-surface p-4"
			onsubmit={save}
			aria-label="Ubah templat {editing}"
		>
			<h2 class="text-lg font-semibold">Ubah {editing}</h2>
			{#if editorError}<ErrorBanner message={editorError} testid="editor-error" />{/if}
			<Textarea id="tpl-body" label="Isi pesan" bind:value={body} required />
			<div class="grid grid-cols-1 gap-4 md:grid-cols-2">
				<Select
					id="tpl-category"
					label="Kategori"
					bind:value={category}
					options={categoryOptions}
				/>
				<Input id="tpl-language" label="Bahasa" bind:value={language} required />
			</div>
			<fieldset class="flex flex-col gap-2">
				<legend class="text-sm font-medium">Variabel (urutan = {'{{1}}'}, {'{{2}}'}, ...)</legend>
				{#each variables as v, i (i)}
					<div class="grid grid-cols-1 items-end gap-2 md:grid-cols-[1fr_1fr_auto]">
						<Input id="var-name-{i}" label="Nama variabel {i + 1}" bind:value={v.name} required />
						<Input
							id="var-example-{i}"
							label="Contoh variabel {i + 1}"
							bind:value={v.example}
							required
						/>
						<Button
							type="button"
							variant="secondary"
							onclick={() => (variables = variables.filter((_, j) => j !== i))}
							aria-label="Hapus variabel {i + 1}"
						>
							Hapus
						</Button>
					</div>
				{/each}
				<div>
					<Button
						type="button"
						variant="secondary"
						onclick={() => (variables = [...variables, { name: '', example: '' }])}
					>
						Tambah variabel
					</Button>
				</div>
			</fieldset>
			<label class="flex items-center gap-2 text-sm">
				<input
					type="checkbox"
					bind:checked={active}
					class="size-4 focus-visible:ring-2 focus-visible:ring-ring"
				/>
				Aktif
			</label>
			<div>
				<p class="text-sm font-medium">Pratinjau</p>
				<p class="rounded-button bg-surface-admin px-3 py-2 text-sm" data-testid="editor-preview">
					{renderPreview(body, variables)}
				</p>
			</div>
			<div class="flex gap-2">
				<Button type="submit" loading={saving}>Simpan</Button>
				<Button type="button" variant="secondary" onclick={() => (editing = null)}>Batal</Button>
			</div>
		</form>
	{/if}
{/if}

{#snippet metaBadge(t: WaTemplate)}
	<StatusBadge label={t.meta_status} tone={statusTone(t.meta_status)} testid="meta-status" />
{/snippet}

{#snippet activeBadge(t: WaTemplate)}
	<StatusBadge
		label={t.is_active ? 'Aktif' : 'Nonaktif'}
		tone={t.is_active ? 'success' : 'neutral'}
		testid="active-status"
	/>
{/snippet}

{#snippet actions(t: WaTemplate)}
	<div class="flex gap-2">
		<Button variant="secondary" onclick={() => open(t)} aria-label="Ubah {t.name}">Ubah</Button>
		<Button
			variant="secondary"
			loading={testing === t.name}
			onclick={() => sendTest(t.name)}
			aria-label="Uji kirim {t.name}"
		>
			Uji kirim
		</Button>
	</div>
{/snippet}

<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteDate } from 'svelte/reactivity';
	import {
		createAnnouncement,
		dateTime,
		deleteAnnouncement,
		listAnnouncements,
		patchAnnouncement,
		type Announcement
	} from '#lib/api/console.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Modal from '#lib/components/admin/Modal.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import { messageOf } from '#lib/errors.ts';

	const severities = [
		{ value: 'INFO', label: 'Info' },
		{ value: 'WARNING', label: 'Peringatan' }
	];
	const audiences = [
		{ value: 'ALL', label: 'Semua' },
		{ value: 'BUYER', label: 'Pembeli' },
		{ value: 'SELLER', label: 'Penjual' }
	];
	/** Nilai `datetime-local` (waktu lokal peramban) -> ISO UTC. */
	const toIso = (local: string) => (local ? new Date(local).toISOString() : '');
	const localNow = (plusHours = 0) => {
		const d = new SvelteDate(Date.now() + plusHours * 3_600_000);
		d.setMinutes(d.getMinutes() - d.getTimezoneOffset());
		return d.toISOString().slice(0, 16);
	};

	let rows = $state<Announcement[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);
	let open = $state(false);
	let formError = $state('');
	let busy = $state(false);
	let form = $state({
		title: '',
		body: '',
		severity: 'INFO',
		audience: 'ALL',
		starts: localNow(),
		ends: localNow(24)
	});

	async function load() {
		error = '';
		try {
			rows = await listAnnouncements();
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const audienceLabel = (a: Announcement) =>
		audiences.find((x) => x.value === a.audience)?.label ?? '';
	const columns: Column<Announcement>[] = [
		{ key: 'title', label: 'Judul', custom: true, value: (a) => a.title },
		{ key: 'audience', label: 'Untuk', value: audienceLabel },
		{ key: 'window', label: 'Tampil', custom: true, value: (a) => a.starts_at },
		{
			key: 'status',
			label: 'Status',
			custom: true,
			value: (a) => (a.is_active ? 'Aktif' : 'Nonaktif')
		},
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		formError = '';
		try {
			await createAnnouncement({
				title: form.title,
				body: form.body,
				severity: form.severity as Announcement['severity'],
				audience: form.audience as Announcement['audience'],
				starts_at: toIso(form.starts),
				ends_at: toIso(form.ends),
				is_active: true
			});
			open = false;
			form = {
				title: '',
				body: '',
				severity: 'INFO',
				audience: 'ALL',
				starts: localNow(),
				ends: localNow(24)
			};
			await load();
		} catch (err) {
			formError = messageOf(err);
		} finally {
			busy = false;
		}
	}
	async function act(fn: () => Promise<unknown>) {
		error = '';
		try {
			await fn();
			await load();
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<svelte:head><title>Pengumuman · Admin DariDanKe</title></svelte:head>

<PageHeader title="Pengumuman" sub="Banner untuk pembeli dan penjual">
	{#snippet actions()}
		{#if !denied}<Button onclick={() => (open = true)} data-testid="ann-create">
				Buat pengumuman
			</Button>{/if}
	{/snippet}
</PageHeader>
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<ResponsiveTable
		caption="Pengumuman"
		testid="admin-announcements"
		rowTestid="ann-row"
		emptyTestid="ann-empty"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Belum ada pengumuman"
		emptyMessage="Buat pengumuman dengan tombol di kanan atas."
	>
		{#snippet cell(a, c)}
			{#if c.key === 'title'}
				{@render title(a)}
			{:else if c.key === 'window'}
				<span class="text-sm tabular-nums">{dateTime(a.starts_at)} – {dateTime(a.ends_at)}</span>
			{:else if c.key === 'status'}
				{@render badge(a)}
			{:else}
				{@render actions(a)}
			{/if}
		{/snippet}
		{#snippet card(a)}
			<div class="flex items-center justify-between gap-3">
				{@render title(a)}
				{@render badge(a)}
			</div>
			<p class="text-sm text-muted">{audienceLabel(a)}</p>
			<p class="text-sm tabular-nums text-muted">{dateTime(a.starts_at)} – {dateTime(a.ends_at)}</p>
			<div class="mt-2">{@render actions(a)}</div>
		{/snippet}
	</ResponsiveTable>
{/if}

{#if open}
	<Modal title="Buat pengumuman" testid="ann-dialog" onclose={() => (open = false)}>
		<form class="flex flex-col gap-3" onsubmit={submit}>
			{#if formError}<ErrorBanner message={formError} testid="ann-error" />{/if}
			<Input
				id="ann-title"
				label="Judul (3-80 karakter)"
				bind:value={form.title}
				maxlength={80}
				data-testid="ann-title-input"
			/>
			<Textarea
				id="ann-body"
				label="Isi (maks 300 karakter)"
				bind:value={form.body}
				maxlength={300}
				data-testid="ann-body-input"
			/>
			<div class="grid grid-cols-2 gap-3">
				<Select id="ann-sev" label="Tingkat" options={severities} bind:value={form.severity} />
				<Select id="ann-aud" label="Untuk" options={audiences} bind:value={form.audience} />
			</div>
			<div class="grid grid-cols-2 gap-3">
				<Input
					id="ann-start"
					label="Mulai"
					type="datetime-local"
					bind:value={form.starts}
					data-testid="ann-start"
				/>
				<Input
					id="ann-end"
					label="Selesai"
					type="datetime-local"
					bind:value={form.ends}
					data-testid="ann-end"
				/>
			</div>
			<div class="flex justify-end gap-2">
				<Button type="button" variant="secondary" onclick={() => (open = false)}>Batal</Button>
				<Button type="submit" loading={busy} data-testid="ann-submit">Simpan</Button>
			</div>
		</form>
	</Modal>
{/if}

{#snippet title(a: Announcement)}
	<span>
		<span class="font-medium" data-testid="ann-title">{a.title}</span>
		<span class="block text-xs text-muted">{a.body}</span>
	</span>
{/snippet}

{#snippet badge(a: Announcement)}
	<StatusBadge
		label={a.is_active ? 'Aktif' : 'Nonaktif'}
		tone={a.is_active ? 'success' : 'neutral'}
	/>
{/snippet}

{#snippet actions(a: Announcement)}
	<div class="flex gap-2">
		<Button
			variant="secondary"
			onclick={() => act(() => patchAnnouncement(a.id, { is_active: !a.is_active }))}
			data-testid="ann-toggle"
		>
			{a.is_active ? 'Nonaktifkan' : 'Aktifkan'}
		</Button>
		<Button
			variant="danger"
			onclick={() => act(() => deleteAnnouncement(a.id))}
			data-testid="ann-delete"
		>
			Hapus
		</Button>
	</div>
{/snippet}

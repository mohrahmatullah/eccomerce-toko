<script lang="ts">
	import { onMount } from 'svelte';
	import {
		auditCsvPath,
		dateTime,
		downloadCsv,
		listAudit,
		type AuditRow
	} from '#lib/api/console.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import { messageOf } from '#lib/errors.ts';

	let action = $state('');
	let rows = $state<AuditRow[]>([]);
	let next = $state<string | null>(null);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load(more = false) {
		loading = rows.length === 0;
		error = '';
		try {
			const r = await listAudit({
				action: action.trim(),
				cursor: more ? (next ?? undefined) : undefined
			});
			rows = more ? [...rows, ...r.rows] : r.rows;
			next = r.next;
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(() => load());

	const columns: Column<AuditRow>[] = [
		{ key: 'time', label: 'Waktu', custom: true, value: (r) => r.created_at },
		{ key: 'admin', label: 'Admin', value: (r) => r.admin_email ?? '-' },
		{ key: 'action', label: 'Aksi', custom: true, value: (r) => r.action },
		{ key: 'target', label: 'Target', value: (r) => `${r.target_type} · ${r.target_id}` },
		{ key: 'reason', label: 'Alasan', value: (r) => r.reason ?? '-' }
	];

	const apply = (e: SubmitEvent) => {
		e.preventDefault();
		return load();
	};
	async function exportCsv() {
		error = '';
		try {
			await downloadCsv(auditCsvPath({ action: action.trim() }), 'audit-log.csv');
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<svelte:head><title>Audit log · Admin DariDanKe</title></svelte:head>

<PageHeader title="Audit log" sub="Catatan tindakan admin, hanya baca" />
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<form class="flex max-w-xl flex-wrap items-end gap-2" onsubmit={apply} role="search">
		<div class="min-w-0 flex-1 basis-full sm:basis-0">
			<Input
				id="audit-action"
				label="Filter aksi (mis. USER_SUSPEND)"
				bind:value={action}
				data-testid="audit-action"
			/>
		</div>
		<Button type="submit" data-testid="audit-filter">Terapkan</Button>
		<Button type="button" variant="secondary" onclick={exportCsv} data-testid="audit-export">
			Ekspor CSV
		</Button>
	</form>
	<ResponsiveTable
		caption="Audit log (hanya baca)"
		testid="admin-audit"
		rowTestid="audit-row"
		emptyTestid="audit-empty"
		{columns}
		{rows}
		{loading}
		{error}
		onretry={() => load()}
		onmore={next ? () => load(true) : undefined}
		emptyTitle="Tidak ada catatan"
		emptyMessage="Ubah filter aksi untuk melihat catatan lain."
	>
		{#snippet cell(r, c)}
			{#if c.key === 'time'}
				<span class="text-sm tabular-nums">{dateTime(r.created_at)}</span>
			{:else}
				<span class="font-medium" data-testid="audit-action-cell">{r.action}</span>
			{/if}
		{/snippet}
		{#snippet card(r)}
			<p class="font-medium" data-testid="audit-action-cell">{r.action}</p>
			<p class="text-sm tabular-nums text-muted">
				{dateTime(r.created_at)} · {r.admin_email ?? '-'}
			</p>
			<p class="text-sm [overflow-wrap:anywhere]">{r.target_type} · {r.target_id}</p>
			<p class="text-sm text-muted">{r.reason ?? '-'}</p>
		{/snippet}
	</ResponsiveTable>
{/if}

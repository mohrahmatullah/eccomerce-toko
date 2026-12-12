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
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Table from '#lib/components/ui/Table.svelte';
	import { messageOf } from '#lib/errors.ts';

	let action = $state('');
	let rows = $state<AuditRow[]>([]);
	let next = $state<string | null>(null);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);

	async function load(more = false) {
		loading = true;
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

<h1 class="text-2xl font-semibold">Audit log</h1>
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<form class="flex max-w-xl items-end gap-2" onsubmit={apply} role="search">
		<div class="flex-1">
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
	{#if error}<ErrorBanner message={error} />{/if}
	{#if loading && rows.length === 0}
		<p>Memuat…</p>
	{:else if rows.length === 0}
		<p data-testid="audit-empty">Tidak ada catatan.</p>
	{:else}
		<Table caption="Audit log (hanya baca)" testid="admin-audit">
			{#snippet head()}
				<th class="px-3">Waktu</th><th class="px-3">Admin</th><th class="px-3">Aksi</th>
				<th class="px-3">Target</th><th class="px-3">Alasan</th>
			{/snippet}
			{#each rows as r (r.id)}
				<tr data-testid="audit-row">
					<td class="px-3 text-sm tabular-nums">{dateTime(r.created_at)}</td>
					<td class="px-3 text-sm">{r.admin_email ?? '-'}</td>
					<td class="px-3 font-medium" data-testid="audit-action-cell">{r.action}</td>
					<td class="px-3 text-sm">{r.target_type} · {r.target_id}</td>
					<td class="px-3 text-sm">{r.reason ?? '-'}</td>
				</tr>
			{/each}
		</Table>
		{#if next}
			<div>
				<Button variant="secondary" {loading} onclick={() => load(true)} data-testid="audit-more">
					Muat lebih banyak
				</Button>
			</div>
		{/if}
	{/if}
{/if}

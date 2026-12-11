<script lang="ts">
	import { downloadCsv, reportPath } from '#lib/api/console.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import { messageOf } from '#lib/errors.ts';

	const reports = [
		{ id: 'orders', title: 'Laporan Pesanan', note: 'Pesanan 31 hari terakhir.' },
		{ id: 'stores', title: 'Laporan Toko', note: 'Semua toko dan statusnya.' },
		{
			id: 'cancellations',
			title: 'Laporan Pembatalan',
			note: 'Pesanan batal, ditolak, atau batal otomatis (31 hari).'
		}
	] as const;
	let error = $state('');
	let busy = $state<string | null>(null);

	async function download(id: (typeof reports)[number]['id']) {
		busy = id;
		error = '';
		try {
			await downloadCsv(reportPath(id), `${id}.csv`);
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = null;
		}
	}
</script>

<svelte:head><title>Laporan · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Laporan</h1>
{#if error}<ErrorBanner message={error} />{/if}
<div class="grid grid-cols-1 gap-3 md:grid-cols-3">
	{#each reports as r (r.id)}
		<div class="flex flex-col gap-3 rounded-card border border-border-admin bg-surface p-4">
			<h2 class="font-semibold">{r.title}</h2>
			<p class="text-sm text-muted">{r.note}</p>
			<div>
				<Button
					variant="secondary"
					loading={busy === r.id}
					onclick={() => download(r.id)}
					data-testid="report-{r.id}"
				>
					Unduh CSV
				</Button>
			</div>
		</div>
	{/each}
</div>

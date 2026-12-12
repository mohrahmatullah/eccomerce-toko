<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { getStrikes, submitAppeal, type StrikeSummary } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	let data = $state<StrikeSummary | null>(null);
	let loading = $state(true);
	let error = $state('');
	let appealOpen = $state(false);
	let reason = $state('');
	let appealMsg = $state('');
	let forbidden = $state(false);

	const CODE: Record<string, string> = {
		SELLER_TIMEOUT: 'Tidak merespons pesanan',
		SELLER_CANCEL: 'Pembatalan oleh penjual',
		SELLER_NOT_DISPATCHED: 'Pesanan tidak dikirim',
		MOCK_GPS: 'Lokasi palsu terdeteksi'
	};
	const tgl = (iso: string) =>
		new Date(iso).toLocaleDateString('id-ID', {
			day: '2-digit',
			month: 'short',
			year: 'numeric',
			timeZone: 'Asia/Jakarta'
		});

	onMount(() => {
		void (async () => {
			try {
				data = await getStrikes();
			} catch (e) {
				// Sesi admin (tanpa token penjual) atau peran salah: halaman penolakan, bukan data.
				if (
					(e instanceof ApiError && e.status === 403) ||
					(e instanceof ApiError && e.status === 401 && localStorage.getItem('ddk_admin_role'))
				)
					forbidden = true;
				else if (e instanceof ApiError && e.status === 401)
					await goto(resolve('/(seller)/seller/(auth)/login'));
				else error = messageOf(e);
			} finally {
				loading = false;
			}
		})();
	});

	async function appeal(e: SubmitEvent) {
		e.preventDefault();
		error = '';
		appealMsg = '';
		try {
			await submitAppeal(reason);
			appealMsg = 'Banding terkirim. Tim kami akan meninjau.';
			reason = '';
			appealOpen = false;
		} catch (err) {
			error = messageOf(err);
		}
	}
</script>

<svelte:head><title>Strike · Penjual DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Strike</h1>
{#if error}<ErrorBanner message={error} />{/if}
{#if forbidden}
	<p role="alert" data-testid="strikes-forbidden">Anda tidak berhak mengakses halaman ini.</p>
{/if}
{#if appealMsg}<p role="status" data-testid="appeal-done">{appealMsg}</p>{/if}
{#if loading}
	<p>Memuat…</p>
{:else if forbidden}
	<!-- ditolak di atas -->
{:else if data}
	{#if data.warning}
		<p
			role="alert"
			class="rounded-card bg-surface p-4 font-medium shadow-card"
			data-testid="strikes-warning-banner"
		>
			Satu strike lagi menangguhkan toko Anda
		</p>
	{/if}
	{#if data.items.length === 0}
		<p data-testid="strikes-empty">Belum ada strike</p>
	{:else}
		<table class="w-full text-left text-sm" data-testid="strikes-table">
			<thead>
				<tr><th class="py-2">Alasan</th><th>Tanggal</th><th>Kedaluwarsa</th><th>Status</th></tr>
			</thead>
			<tbody>
				{#each data.items as s (s.id)}
					<tr data-testid="strike-row">
						<td class="py-2">{CODE[s.code] ?? s.code}</td>
						<td>{tgl(s.created_at)}</td>
						<td>{tgl(s.expires_at)}</td>
						<td>{s.active ? 'Aktif' : 'Tidak aktif'}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	{/if}
	<button
		type="button"
		class="mt-4 w-fit rounded-control px-4 py-2 font-medium underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		data-testid="strike-appeal-link"
		onclick={() => (appealOpen = !appealOpen)}
	>
		Ajukan banding
	</button>
	{#if appealOpen}
		<form class="flex flex-col gap-2" onsubmit={appeal}>
			<label class="flex flex-col gap-1 text-sm">
				Alasan banding
				<textarea
					class="rounded-control border border-border p-2"
					bind:value={reason}
					maxlength="1000"
					rows="3"></textarea>
			</label>
			<button
				type="submit"
				class="w-fit rounded-control bg-primary px-4 py-2 font-medium text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
				disabled={reason.trim() === ''}
			>
				Kirim banding
			</button>
		</form>
	{/if}
{/if}

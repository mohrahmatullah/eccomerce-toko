<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { getStrikes, submitAppeal, type StrikeSummary } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import EmptyState from '#lib/components/ui/EmptyState.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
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

	async function load() {
		error = '';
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
	}
	onMount(load);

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

<PageHeader title="Strike" sub="Pelanggaran yang mempengaruhi status toko" />
{#if error}<ErrorState message={error} onretry={load} />{/if}
{#if forbidden}
	<p role="alert" data-testid="strikes-forbidden">Anda tidak berhak mengakses halaman ini.</p>
{/if}
{#if appealMsg}<p role="status" data-testid="appeal-done">{appealMsg}</p>{/if}
{#if loading}
	<Skeleton variant="card" lines={3} />
{:else if forbidden}
	<!-- ditolak di atas -->
{:else if data}
	{#if data.warning}
		<p
			role="alert"
			class="rounded-card bg-warning-soft p-4 font-medium text-foreground shadow-card"
			data-testid="strikes-warning-banner"
		>
			Satu strike lagi menangguhkan toko Anda
		</p>
	{/if}
	{#if data.items.length === 0}
		<EmptyState testid="strikes-empty" title="Belum ada strike" />
	{:else}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3" data-testid="strikes-table">
			{#each data.items as s (s.id)}
				<li
					class="flex min-w-0 flex-col gap-2 rounded-card bg-surface p-4 shadow-card"
					data-testid="strike-row"
				>
					<div class="flex items-start justify-between gap-3">
						<span class="font-semibold">{CODE[s.code] ?? s.code}</span>
						<StatusBadge
							label={s.active ? 'Aktif' : 'Tidak aktif'}
							tone={s.active ? 'danger' : 'neutral'}
						/>
					</div>
					<p class="text-sm tabular-nums text-muted">
						{tgl(s.created_at)} · kedaluwarsa {tgl(s.expires_at)}
					</p>
				</li>
			{/each}
		</ul>
	{/if}
	<div>
		<Button
			type="button"
			variant="secondary"
			data-testid="strike-appeal-link"
			onclick={() => (appealOpen = !appealOpen)}
		>
			Ajukan banding
		</Button>
	</div>
	{#if appealOpen}
		<form class="flex max-w-lg flex-col gap-2" onsubmit={appeal}>
			<label class="flex flex-col gap-1 text-sm font-medium">
				Alasan banding
				<textarea
					class="rounded-button border border-border bg-surface p-2 text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
					bind:value={reason}
					maxlength="1000"
					rows="3"></textarea>
			</label>
			<div>
				<Button type="submit" disabled={reason.trim() === ''}>Kirim banding</Button>
			</div>
		</form>
	{/if}
{/if}

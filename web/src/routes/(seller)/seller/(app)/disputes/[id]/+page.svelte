<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		getDispute,
		markRefundPaid,
		respondDispute,
		returnPickedUp,
		sellerEvidenceUrl,
		uploadMedia,
		type DisputeDetail
	} from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import EvidenceGallery from '#lib/components/disputes/EvidenceGallery.svelte';
	import {
		disputeLabel,
		disputeTone,
		fmtTime,
		reasonLabel,
		refundLabel,
		refundTone,
		remaining
	} from '#lib/components/disputes/labels.ts';
	import { rupiah } from '#lib/components/orders/status.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import { messageOf } from '#lib/errors.ts';

	let d = $state<DisputeDetail | null>(null);
	let error = $state('');
	let notFound = $state(false);
	let busy = $state(false);
	let contesting = $state(false);
	let message = $state('');
	let photo = $state<File | null>(null);
	let note = $state('');
	let proof = $state<File | null>(null);
	const id = page.params.id ?? '';

	async function load() {
		error = '';
		try {
			d = await getDispute(id);
		} catch (e) {
			if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else if (e instanceof ApiError && e.status === 404) notFound = true;
			else error = messageOf(e);
		}
	}
	async function act(fn: () => Promise<unknown>) {
		busy = true;
		error = '';
		try {
			await fn();
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
			await load();
		}
	}
	const accept = () => act(() => respondDispute(id, { action: 'ACCEPT' }));
	const contest = () =>
		act(async () => {
			const media_ids = photo ? [await uploadMedia(photo, 'DISPUTE_PHOTO')] : [];
			await respondDispute(id, { action: 'CONTEST', message: message.trim(), media_ids });
			contesting = false;
		});
	const markPaid = () =>
		act(async () => {
			const proof_media_id = proof ? await uploadMedia(proof, 'DISPUTE_PHOTO') : undefined;
			await markRefundPaid(d!.refund!.id, { note: note.trim(), proof_media_id });
		});
	const pick = (e: Event, set: (f: File | null) => void) =>
		set((e.currentTarget as HTMLInputElement).files?.[0] ?? null);

	onMount(() => void load());
</script>

<svelte:head><title>Detail komplain · Penjual DariDanKe</title></svelte:head>

{#if notFound}
	<div role="alert" class="rounded-card bg-surface p-4 shadow-card" data-testid="dispute-not-found">
		Data tidak ditemukan.
	</div>
{:else}
	<h1 class="text-2xl font-semibold">Detail komplain</h1>
	{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}
	{#if d}
		<div class="flex flex-col gap-4" data-testid="seller-dispute-detail">
			<section class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card">
				<div class="flex items-center justify-between gap-3">
					<span class="font-semibold">{d.order_code}</span>
					<StatusBadge
						label={disputeLabel(d.status)}
						tone={disputeTone(d.status)}
						testid="dispute-status"
					/>
				</div>
				<p class="text-sm text-muted">
					{reasonLabel(d.reason)} · diminta {rupiah(d.requested_amount)}
				</p>
				<p data-testid="dispute-description">{d.description}</p>
				{#if d.seller_awaiting}
					<p class="font-medium" data-testid="dispute-deadline">
						{remaining(d.seller_deadline_at)} untuk menanggapi
					</p>
				{/if}
			</section>

			<section class="flex flex-col gap-2" aria-label="Bukti">
				<h2 class="font-semibold">Bukti</h2>
				<EvidenceGallery items={d.evidence} fetchUrl={(m) => sellerEvidenceUrl(id, m)} />
			</section>

			{#if d.messages.length > 0}
				<section class="flex flex-col gap-1" aria-label="Pesan">
					<h2 class="font-semibold">Pesan</h2>
					{#each d.messages as m (m.id)}
						<p class="text-sm"><span class="font-medium">{m.role}:</span> {m.body}</p>
					{/each}
				</section>
			{/if}

			{#if d.status === 'OPEN' && d.seller_awaiting}
				<section
					class="flex flex-col gap-3 rounded-card bg-surface p-4 shadow-card"
					aria-label="Tanggapan"
				>
					{#if !contesting}
						<div class="flex gap-3">
							{#if d.reason !== 'DELIVERY_FAILED_CONTEST'}
								<Button
									variant="secondary"
									loading={busy}
									onclick={accept}
									data-testid="dispute-accept"
								>
									Setuju refund
								</Button>
							{/if}
							<Button
								variant="cta"
								onclick={() => (contesting = true)}
								data-testid="dispute-contest"
							>
								Bantah
							</Button>
						</div>
					{:else}
						<Textarea
							id="dispute-message"
							label="Alasan bantahan"
							bind:value={message}
							maxlength={1000}
							data-testid="dispute-message"
						/>
						<label class="flex flex-col gap-1 text-sm font-medium" for="dispute-photo">
							Foto bukti
							<input
								id="dispute-photo"
								type="file"
								accept="image/jpeg,image/png,image/webp"
								data-testid="dispute-photo"
								onchange={(e) => pick(e, (f) => (photo = f))}
							/>
						</label>
						<Button
							variant="cta"
							disabled={!message.trim()}
							loading={busy}
							onclick={contest}
							data-testid="dispute-contest-submit"
						>
							Kirim bantahan
						</Button>
					{/if}
				</section>
			{:else if d.status === 'SELLER_RESPONDED' || d.status === 'UNDER_REVIEW'}
				<p class="rounded-card bg-surface p-4 shadow-card" data-testid="dispute-waiting">
					Menunggu mediasi
				</p>
			{/if}

			{#if d.refund}
				<section
					class="flex flex-col gap-3 rounded-card bg-surface p-4 shadow-card"
					aria-label="Refund"
				>
					<div class="flex items-center justify-between gap-3">
						<span class="font-semibold">Refund {rupiah(d.refund.amount)}</span>
						<StatusBadge
							label={refundLabel(d.refund.status)}
							tone={refundTone(d.refund.status)}
							testid="refund-status"
						/>
					</div>
					<p class="text-sm text-muted">Batas penyelesaian {fmtTime(d.refund.due_at)}</p>
					{#if d.refund.status === 'PENDING'}
						<Input id="refund-note" label="Catatan pembayaran" bind:value={note} maxlength={300} />
						<label class="flex flex-col gap-1 text-sm font-medium" for="refund-proof">
							Bukti pembayaran (opsional)
							<input
								id="refund-proof"
								type="file"
								accept="image/jpeg,image/png,image/webp"
								data-testid="refund-proof"
								onchange={(e) => pick(e, (f) => (proof = f))}
							/>
						</label>
						<Button
							variant="cta"
							disabled={!note.trim()}
							loading={busy}
							onclick={markPaid}
							data-testid="refund-mark-paid"
						>
							Tandai sudah dibayar
						</Button>
					{:else if d.refund.status === 'SELLER_CLAIMS_PAID'}
						<p data-testid="refund-awaiting">Menunggu konfirmasi pembeli</p>
					{/if}
					{#if d.refund.buyer_reported_not_received}
						<p role="status" class="text-sm text-danger" data-testid="refund-reported">
							Pembeli melaporkan belum menerima refund.
						</p>
					{/if}
				</section>
				{#if d.return_required}
					<section
						class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card"
						aria-label="Retur"
					>
						{#if d.return_status === 'NONE'}
							<Button
								variant="secondary"
								loading={busy}
								onclick={() => act(() => returnPickedUp(id))}
								data-testid="return-picked-up"
							>
								Barang retur sudah diambil
							</Button>
						{:else if d.return_status === 'PICKED_UP'}
							<p data-testid="return-awaiting">Menunggu konfirmasi pembeli</p>
						{:else}
							<p data-testid="return-confirmed">Retur dikonfirmasi pembeli</p>
						{/if}
					</section>
				{/if}
			{/if}
		</div>
	{/if}
{/if}

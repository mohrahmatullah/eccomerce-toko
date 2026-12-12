<script lang="ts">
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		adminEvidenceUrl,
		canDecideDispute,
		decideDispute,
		forceRefund,
		getAdminDispute,
		markRefundDefaulted,
		reauthAdmin,
		requestEvidence,
		type AdminDisputeDetail
	} from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import EvidenceGallery from '#lib/components/disputes/EvidenceGallery.svelte';
	import {
		DECISION_LABEL,
		disputeLabel,
		disputeTone,
		fmtTime,
		isActive,
		reasonLabel,
		refundLabel,
		refundTone
	} from '#lib/components/disputes/labels.ts';
	import Timeline from '#lib/components/orders/Timeline.svelte';
	import { rupiah } from '#lib/components/orders/status.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import { messageOf } from '#lib/errors.ts';

	let d = $state<AdminDisputeDetail | null>(null);
	let error = $state('');
	let denied = $state(false);
	let busy = $state(false);
	let role = $state<string | null>(null);
	let decision = $state('REFUND_FULL');
	let amount = $state('');
	let note = $state('');
	let noteError = $state('');
	let falseClaim = $state(false);
	let returnRequired = $state(false);
	let needReauth = $state(false);
	let password = $state('');
	let evTo = $state('SELLER');
	let evMessage = $state('');
	let refundNote = $state('');
	const id = page.params.id ?? '';

	const canAct = $derived(canDecideDispute(role));
	const contest = $derived(d?.reason === 'DELIVERY_FAILED_CONTEST');
	const options = $derived(
		(contest
			? ['DELIVERY_FAILED_UPHELD']
			: ['REFUND_FULL', 'REFUND_PARTIAL', 'REJECT_COMPLAINT']
		).map((v) => ({ value: v, label: DECISION_LABEL[v] }))
	);

	async function load() {
		error = '';
		try {
			d = await getAdminDispute(id);
			if (contest) decision = 'DELIVERY_FAILED_UPHELD';
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		}
	}
	async function run(fn: () => Promise<unknown>) {
		busy = true;
		error = '';
		try {
			await fn();
		} catch (e) {
			if (e instanceof ApiError && e.status === 401) needReauth = true;
			else error = messageOf(e);
		} finally {
			busy = false;
			await load();
		}
	}
	function decide() {
		noteError = '';
		if (!note.trim()) {
			noteError = 'Catatan keputusan wajib diisi.';
			return;
		}
		const body = {
			decision,
			note: note.trim(),
			...(decision === 'REFUND_PARTIAL' ? { amount: Number(amount) } : {}),
			...(returnRequired && decision.startsWith('REFUND') ? { return_required: true } : {}),
			...(falseClaim && decision === 'REJECT_COMPLAINT' ? { false_claim: true } : {})
		};
		return run(() => decideDispute(id, body));
	}
	async function reauth() {
		busy = true;
		error = '';
		try {
			await reauthAdmin(password);
			password = '';
			needReauth = false;
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}
	onMount(() => {
		role = localStorage.getItem('ddk_admin_role');
		void load();
	});
</script>

<svelte:head><title>Detail sengketa · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Detail sengketa</h1>
{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}
	{#if d}
		<div class="flex flex-col gap-4" data-testid="admin-dispute-detail">
			<div class="flex flex-wrap items-center gap-3">
				<span class="font-semibold">{d.order_code}</span>
				<StatusBadge
					label={disputeLabel(d.status)}
					tone={disputeTone(d.status)}
					testid="dispute-status"
				/>
				<span>
					{d.store.name} · {reasonLabel(d.reason)} · diminta {rupiah(d.requested_amount)} dari {rupiah(
						d.total_amount
					)}
				</span>
				{#if d.sla_overdue}<StatusBadge label="Lewat SLA" tone="danger" testid="sla-overdue" />{/if}
			</div>
			<p data-testid="dispute-description">{d.description}</p>

			<section class="flex flex-col gap-2" aria-label="Log serah-terima" data-testid="handover-log">
				<h2 class="font-semibold">Log PIN dan GPS</h2>
				{#if d.handover}
					<p class="text-sm">
						PIN terverifikasi: {d.handover.verified_at ? fmtTime(d.handover.verified_at) : 'belum'}
						· jarak penjual {d.handover.seller_distance_m ?? '-'} m
						{#if d.handover.seller_gps}
							· GPS {d.handover.seller_gps.lat.toFixed(5)}, {d.handover.seller_gps.lng.toFixed(5)}
						{/if}
						· percobaan {d.handover.attempts}
					</p>
				{:else}
					<p class="text-sm text-muted">Tidak ada data serah-terima.</p>
				{/if}
				{#if d.delivery_failure}
					<p class="text-sm" data-testid="delivery-failure-log">
						Gagal antar {fmtTime(d.delivery_failure.failed_at)} · menunggu
						{d.delivery_failure.waited_minutes} menit · jarak {d.delivery_failure.distance_m} m
					</p>
				{/if}
			</section>

			<section class="flex flex-col gap-2" aria-label="Bukti">
				<h2 class="font-semibold">Bukti kedua pihak</h2>
				<EvidenceGallery items={d.evidence} fetchUrl={(m) => adminEvidenceUrl(id, m)} />
			</section>
			<section class="flex flex-col gap-1" aria-label="Pesan">
				<h2 class="font-semibold">Pesan</h2>
				{#each d.messages as m (m.id)}
					<p class="text-sm"><span class="font-medium">{m.role}:</span> {m.body}</p>
				{/each}
			</section>
			<Timeline entries={d.timeline} />

			{#if d.decision}
				<p data-testid="dispute-decision">
					Keputusan: {DECISION_LABEL[d.decision] ?? d.decision}
					{d.decision_amount ? ` · ${rupiah(d.decision_amount)}` : ''} — {d.decision_note}
				</p>
			{/if}

			{#if needReauth}
				<div class="flex max-w-md flex-col gap-2" data-testid="reauth-box">
					<Input
						id="reauth-password"
						label="Konfirmasi kata sandi"
						type="password"
						bind:value={password}
					/>
					<Button loading={busy} disabled={!password} onclick={reauth} data-testid="reauth-submit">
						Konfirmasi
					</Button>
				</div>
			{/if}

			{#if canAct && isActive(d.status)}
				<section
					class="flex max-w-md flex-col gap-3"
					aria-label="Form keputusan"
					data-testid="decision-form"
				>
					<h2 class="font-semibold">Keputusan mediator</h2>
					<Select id="decision" label="Keputusan" {options} bind:value={decision} />
					{#if decision === 'REFUND_PARTIAL'}
						<Input
							id="amount"
							label="Nominal refund (Rp)"
							type="number"
							min="1"
							bind:value={amount}
						/>
					{/if}
					{#if decision.startsWith('REFUND')}
						<label class="flex items-center gap-2 text-sm">
							<input type="checkbox" bind:checked={returnRequired} data-testid="return-required" />
							Barang harus dikembalikan
						</label>
					{/if}
					{#if decision === 'REJECT_COMPLAINT'}
						<label class="flex items-center gap-2 text-sm">
							<input type="checkbox" bind:checked={falseClaim} data-testid="false-claim" />
							Klaim terbukti fiktif (strike pembeli)
						</label>
					{/if}
					<Textarea
						id="decision-note"
						label="Catatan keputusan"
						bind:value={note}
						maxlength={1000}
						error={noteError}
						data-testid="decision-note"
					/>
					<Button variant="cta" loading={busy} onclick={decide} data-testid="decision-submit">
						Putuskan
					</Button>
				</section>
				<section class="flex max-w-md flex-col gap-3" aria-label="Minta bukti">
					<Select
						id="ev-to"
						label="Minta bukti dari"
						options={[
							{ value: 'SELLER', label: 'Penjual' },
							{ value: 'BUYER', label: 'Pembeli' }
						]}
						bind:value={evTo}
					/>
					<Textarea
						id="ev-message"
						label="Pesan permintaan"
						bind:value={evMessage}
						maxlength={1000}
					/>
					<Button
						variant="secondary"
						disabled={!evMessage.trim()}
						loading={busy}
						onclick={() =>
							run(async () => {
								await requestEvidence(id, evTo, evMessage.trim());
								evMessage = '';
							})}
						data-testid="request-evidence"
					>
						Minta bukti tambahan
					</Button>
				</section>
			{/if}

			{#if d.refund}
				<section
					class="flex max-w-md flex-col gap-3"
					aria-label="Refund"
					data-testid="refund-panel"
				>
					<div class="flex items-center gap-3">
						<span class="font-semibold">Refund {rupiah(d.refund.amount)}</span>
						<StatusBadge
							label={refundLabel(d.refund.status)}
							tone={refundTone(d.refund.status)}
							testid="refund-status"
						/>
					</div>
					<p class="text-sm text-muted">Batas {fmtTime(d.refund.due_at)}</p>
					{#if d.refund.buyer_reported_not_received}
						<StatusBadge
							label="Dilaporkan belum diterima"
							tone="warning"
							testid="refund-reported"
						/>
					{/if}
					{#if canAct && ['PENDING', 'SELLER_CLAIMS_PAID'].includes(d.refund.status)}
						<Input
							id="refund-note"
							label="Catatan tindakan refund"
							bind:value={refundNote}
							maxlength={1000}
						/>
						<div class="flex gap-3">
							<Button
								variant="secondary"
								disabled={!refundNote.trim()}
								loading={busy}
								onclick={() => run(() => forceRefund(d!.refund!.id, refundNote.trim()))}
								data-testid="refund-force"
							>
								Paksa selesai
							</Button>
							<Button
								variant="danger"
								disabled={!refundNote.trim() || !d.refund.buyer_reported_not_received}
								loading={busy}
								onclick={() => run(() => markRefundDefaulted(d!.refund!.id, refundNote.trim()))}
								data-testid="refund-defaulted"
							>
								Tandai wanprestasi
							</Button>
						</div>
					{/if}
				</section>
			{/if}
		</div>
	{/if}
{/if}

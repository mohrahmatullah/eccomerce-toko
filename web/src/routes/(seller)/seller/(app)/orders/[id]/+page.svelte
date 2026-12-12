<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		acceptOrder,
		cancelOrder,
		deliverOrder,
		dispatchOrder,
		getOrder,
		markPreparing,
		orderMessages,
		postOrderMessage,
		rejectOrder,
		reissuePin,
		resolveOrder,
		type ChatMessage,
		type SellerOrder
	} from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import PinInput from '#lib/components/orders/PinInput.svelte';
	import Timeline from '#lib/components/orders/Timeline.svelte';
	import { rupiah, statusLabel, statusTone } from '#lib/components/orders/status.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
	const PICK = { value: '', label: 'Pilih alasan' };
	const REJECT = [
		PICK,
		{ value: 'OUT_OF_STOCK', label: 'Stok habis' },
		{ value: 'TOO_FAR', label: 'Terlalu jauh' },
		{ value: 'STORE_BUSY', label: 'Toko sibuk' },
		{ value: 'OTHER', label: 'Lainnya' }
	];
	const CANCEL = [
		PICK,
		{ value: 'OUT_OF_STOCK', label: 'Stok habis' },
		{ value: 'BUYER_UNREACHABLE', label: 'Pembeli tidak bisa dihubungi' },
		{ value: 'ADDRESS_INVALID', label: 'Alamat tidak valid' },
		{ value: 'STORE_CLOSED', label: 'Toko tutup' },
		{ value: 'OTHER', label: 'Lainnya' }
	];

	let order = $state<SellerOrder | null>(null);
	let chat = $state<ChatMessage[]>([]);
	let error = $state('');
	let pinError = $state('');
	let busy = $state(false);
	let reason = $state('');
	let stockShort = $state(false);
	let msg = $state('');
	let id = '';

	const chatOpen = $derived(
		!!order &&
			['ACCEPTED', 'PREPARING', 'OUT_FOR_DELIVERY', 'DELIVERED_PAID'].includes(order.status)
	);

	const here = (): Promise<{ lat: number; lng: number }> =>
		new Promise((res, rej) =>
			navigator.geolocation
				? navigator.geolocation.getCurrentPosition(
						(p) => res({ lat: p.coords.latitude, lng: p.coords.longitude }),
						() => rej(new Error('Lokasi tidak tersedia. Aktifkan izin lokasi.'))
					)
				: rej(new Error('Peramban tidak mendukung lokasi.'))
		);

	async function load() {
		if (!id) return retry();
		try {
			order = await getOrder(id);
			if (chatOpen) chat = await orderMessages(id);
		} catch (e) {
			if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else error = messageOf(e);
		}
	}
	// Coba lagi: id belum terselesaikan (resolveOrder gagal) maka ulangi dari awal.
	async function retry() {
		error = '';
		const p = page.params.id ?? '';
		try {
			id = UUID.test(p) ? p : (await resolveOrder(p)).order_id;
		} catch (e) {
			error = messageOf(e);
			return;
		}
		await load();
	}
	async function act(fn: () => Promise<unknown>) {
		busy = true;
		error = '';
		stockShort = false;
		try {
			await fn();
		} catch (e) {
			error = messageOf(e);
			stockShort = e instanceof ApiError && e.code === 'INSUFFICIENT_STOCK';
		} finally {
			busy = false;
			await load();
		}
	}
	async function verify(pin: string) {
		pinError = '';
		busy = true;
		try {
			const p = await here();
			await deliverOrder(id, { pin, ...p });
		} catch (e) {
			pinError = messageOf(e);
		} finally {
			busy = false;
			await load();
		}
	}
	async function send() {
		const body = msg.trim();
		if (!body) return;
		await act(() => postOrderMessage(id, body));
		msg = '';
	}

	onMount(() => {
		// Tautan WhatsApp memakai short_code; retry() mengubahnya ke id pesanan.
		void retry();
		const t = setInterval(() => id && load(), 15000);
		return () => clearInterval(t);
	});
</script>

<svelte:head><title>Detail pesanan · DariDanKe</title></svelte:head>

<div data-testid="seller-order-detail" class="flex flex-col gap-4">
	<PageHeader title="Detail pesanan" />
	{#if error}<ErrorState message={error} onretry={retry} />{/if}
	{#if !order && !error}<Skeleton variant="card" lines={3} />{/if}
	{#if stockShort}
		<div role="alert" class="flex flex-wrap items-center gap-3" data-testid="stock-short">
			<a
				class="font-semibold text-primary hover:underline"
				href={resolve('/(seller)/seller/(app)/products')}
			>
				Sesuaikan stok
			</a>
			<span>atau tolak pesanan dengan alasan stok habis.</span>
		</div>
	{/if}
	{#if order}
		<div class="flex items-center gap-3">
			<span class="font-semibold tabular-nums" data-testid="order-code">{order.order_code}</span>
			<StatusBadge
				label={statusLabel(order.status)}
				tone={statusTone(order.status)}
				testid="order-status"
			/>
		</div>

		<section class="rounded-card bg-surface p-4 shadow-card" aria-label="Pembeli">
			<p>{order.recipient_name}</p>
			{#if order.recipient_phone}
				<p data-testid="buyer-phone">{order.recipient_phone}</p>
				{#if order.address_text}<p data-testid="buyer-address">{order.address_text}</p>{/if}
				{#if order.address_hidden}
					<p class="text-muted" data-testid="address-hidden">
						Alamat disembunyikan setelah masa tampil berakhir.
					</p>
				{/if}
			{:else}
				<p class="text-muted" data-testid="address-summary">{order.address_summary}</p>
			{/if}
			{#if order.buyer_note}<p class="text-sm text-muted">Catatan: {order.buyer_note}</p>{/if}
		</section>

		<section class="rounded-card bg-surface p-4 shadow-card" aria-label="Item">
			<ul>
				{#each order.items as it, i (i)}
					<li class="flex justify-between">
						<span>{it.qty} {it.unit} {it.product_name}</span>
						<span class="tabular-nums">{rupiah(it.line_total)}</span>
					</li>
				{/each}
			</ul>
			<p class="mt-2 font-semibold tabular-nums" data-testid="order-total">
				Total {rupiah(order.total_amount)} · bayar tunai (COD)
			</p>
		</section>

		{#if order.status === 'PENDING_SELLER'}
			<!-- Lengket di atas bilah tab (ponsel) agar Tolak dan Terima terlihat tanpa menggulir. -->
			<div
				class="sticky bottom-20 z-10 flex flex-wrap items-end gap-3 rounded-card bg-surface p-3 shadow-card md:bottom-0"
				data-testid="order-action-bar"
			>
				<Select id="reject-reason" label="Alasan tolak" options={REJECT} bind:value={reason} />
				<Button
					variant="danger"
					disabled={busy || !reason}
					onclick={() => act(() => rejectOrder(id, reason))}
					data-testid="reject"
				>
					Tolak
				</Button>
				<Button
					variant="cta"
					disabled={busy}
					onclick={() => act(() => acceptOrder(id, order!.version))}
					data-testid="accept"
				>
					Terima
				</Button>
			</div>
		{/if}
		{#if order.status === 'ACCEPTED'}
			<Button disabled={busy} onclick={() => act(() => markPreparing(id))} data-testid="preparing">
				Mulai siapkan
			</Button>
		{/if}
		{#if order.status === 'ACCEPTED' || order.status === 'PREPARING'}
			<Button
				variant="cta"
				disabled={busy}
				onclick={() =>
					act(async () => {
						const p = await here();
						await dispatchOrder(id, p.lat, p.lng);
					})}
				data-testid="dispatch"
			>
				Mulai antar
			</Button>
		{/if}
		{#if order.status === 'OUT_FOR_DELIVERY'}
			<section class="rounded-card bg-surface p-4 shadow-card" aria-label="Serah-terima">
				{#if order.handover}
					<p data-testid="attempts-left">Sisa percobaan PIN: {order.handover.attempts_left}</p>
					{#if order.handover.locked_until}
						<p role="alert" data-testid="pin-locked">
							PIN terkunci sampai {new Date(order.handover.locked_until).toLocaleTimeString(
								'id-ID'
							)}.
						</p>
					{/if}
				{/if}
				<PinInput
					onsubmit={verify}
					error={pinError}
					disabled={busy || !!order.handover?.locked_until}
					loading={busy}
				/>
				<Button
					variant="secondary"
					disabled={busy}
					onclick={() => act(() => reissuePin(id))}
					data-testid="reissue"
				>
					Terbitkan ulang PIN
				</Button>
			</section>
		{/if}
		{#if ['ACCEPTED', 'PREPARING'].includes(order.status)}
			<div class="flex flex-wrap items-end gap-3">
				<Select id="cancel-reason" label="Alasan batal" options={CANCEL} bind:value={reason} />
				<Button
					variant="danger"
					disabled={busy || !reason}
					onclick={() => act(() => cancelOrder(id, reason))}
					data-testid="cancel"
				>
					Batalkan
				</Button>
				<p class="w-full text-sm text-muted" data-testid="cancel-warning">
					Pembatalan dapat menambah strike.{reason ? '' : ' Pilih alasan pembatalan.'}
				</p>
			</div>
		{/if}

		<section aria-label="Riwayat">
			<h2 class="font-semibold">Riwayat</h2>
			<Timeline entries={order.timeline} />
		</section>

		{#if chatOpen}
			<section aria-label="Chat" class="flex flex-col gap-2" data-testid="order-chat">
				<h2 class="font-semibold">Chat dengan pembeli</h2>
				{#each chat as m (m.id)}
					<p class={m.mine ? 'text-right' : ''}>{m.body}</p>
				{/each}
				<Input id="chat-body" label="Pesan" bind:value={msg} maxlength={500} />
				<Button
					variant="secondary"
					disabled={busy || !msg.trim()}
					onclick={send}
					data-testid="chat-send"
				>
					Kirim
				</Button>
			</section>
		{/if}
	{/if}
</div>

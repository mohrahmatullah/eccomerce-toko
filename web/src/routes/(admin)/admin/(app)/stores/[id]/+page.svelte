<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import {
		adminRole,
		canManageStores,
		decideStore,
		decideStoreLocation,
		getStore,
		kycDocumentUrl,
		type StoreDecision,
		type StoreDetail
	} from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import { messageOf } from '#lib/errors.ts';

	const id = $derived(page.params.id ?? '');
	const statusLabel = {
		PENDING_REVIEW: 'Menunggu tinjauan',
		ACTIVE: 'Aktif',
		REJECTED: 'Ditolak',
		SUSPENDED: 'Ditangguhkan'
	} as const;
	const docLabel = { KTP: 'KTP', SELFIE_KTP: 'Selfie dengan KTP', STORE_FRONT: 'Foto depan toko' };

	// Aksi yang tersedia per status; alasan wajib untuk tolak dan tangguhkan (server juga menegakkan).
	const actions: Record<
		string,
		Array<{ action: StoreDecision; label: string; reason: boolean }>
	> = {
		PENDING_REVIEW: [
			{ action: 'approve', label: 'Setujui', reason: false },
			{ action: 'reject', label: 'Tolak', reason: true }
		],
		ACTIVE: [{ action: 'suspend', label: 'Tangguhkan', reason: true }],
		SUSPENDED: [{ action: 'activate', label: 'Aktifkan kembali', reason: false }],
		REJECTED: []
	};

	let store = $state<StoreDetail | null>(null);
	let loading = $state(true);
	let error = $state('');
	let notice = $state('');
	let reason = $state('');
	let busy = $state(false);
	const mayDecide = $derived(canManageStores(adminRole()));

	async function load() {
		error = '';
		try {
			store = await getStore(id);
		} catch (err) {
			error =
				err instanceof ApiError && err.status === 404 ? 'Toko tidak ditemukan.' : messageOf(err);
		} finally {
			loading = false;
		}
	}

	async function decide(action: StoreDecision, needsReason: boolean) {
		error = '';
		notice = '';
		if (needsReason && !reason.trim()) {
			error = 'Alasan wajib diisi.';
			return;
		}
		busy = true;
		try {
			await decideStore(id, action, reason.trim() || undefined);
			reason = '';
			notice = 'Keputusan tersimpan.';
			await load();
		} catch (err) {
			error = messageOf(err);
		} finally {
			busy = false;
		}
	}

	async function decideLocation(action: 'approve' | 'reject') {
		error = '';
		notice = '';
		if (action === 'reject' && !reason.trim()) {
			error = 'Alasan wajib diisi.';
			return;
		}
		busy = true;
		try {
			await decideStoreLocation(id, action, reason.trim() || undefined);
			reason = '';
			notice = action === 'approve' ? 'Lokasi baru disetujui.' : 'Permintaan lokasi ditolak.';
		} catch (err) {
			error = messageOf(err);
		} finally {
			busy = false;
		}
	}

	/** URL dibuat saat diklik (umur <= 60 detik) dan dibuka di tab baru; tidak disimpan di halaman. */
	async function openDoc(docType: string) {
		error = '';
		try {
			const { url } = await kycDocumentUrl(id, docType);
			window.open(url, '_blank', 'noopener,noreferrer');
		} catch (err) {
			error = messageOf(err);
		}
	}

	onMount(load);
</script>

<svelte:head><title>Detail toko · Admin DariDanKe</title></svelte:head>

<a class="text-sm text-primary hover:underline" href={resolve('/(admin)/admin/(app)/stores')}>
	← Daftar toko
</a>

{#if loading}
	<Skeleton variant="card" lines={3} />
{:else if store}
	<div class="flex items-center justify-between gap-4">
		<h1 class="text-2xl font-semibold" data-testid="store-name">{store.name}</h1>
		<StatusBadge
			label={statusLabel[store.status]}
			tone={store.status === 'ACTIVE'
				? 'success'
				: store.status === 'PENDING_REVIEW'
					? 'warning'
					: 'danger'}
		/>
	</div>

	<dl class="grid grid-cols-2 gap-2 rounded-card border border-border bg-surface p-4 text-sm">
		{#if mayDecide}
			<dt>KTP</dt>
			<dd data-testid="ktp-last4">•••• •••• •••• {store.ktp_last4 ?? '----'}</dd>
		{/if}
		<dt>Radius antar</dt>
		<dd>{store.delivery_radius_m} m</dd>
		{#if store.status_reason}
			<dt>Alasan status</dt>
			<dd>{store.status_reason}</dd>
		{/if}
	</dl>

	{#if mayDecide}
		<section class="flex flex-col gap-2 rounded-card border border-border bg-surface p-4">
			<h2 class="font-semibold">Dokumen KYC</h2>
			<p class="text-sm">Tautan berlaku 60 detik dan setiap pembukaan tercatat.</p>
			<ul class="flex flex-wrap gap-2">
				{#each store.documents as d (d.doc_type)}
					<li>
						<Button
							type="button"
							variant="secondary"
							disabled={!mayDecide}
							onclick={() => openDoc(d.doc_type)}
							data-testid="doc-{d.doc_type}"
						>
							Lihat {docLabel[d.doc_type]}
						</Button>
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	{#if mayDecide}
		<section class="flex flex-col gap-3 rounded-card border border-border bg-surface p-4">
			<h2 class="font-semibold">Keputusan</h2>
			<Textarea
				id="decision-reason"
				label="Alasan (wajib untuk tolak dan tangguhkan)"
				bind:value={reason}
			/>
			<div class="flex flex-wrap gap-2">
				{#each actions[store.status] ?? [] as a (a.action)}
					<Button
						type="button"
						variant={a.action === 'approve' || a.action === 'activate' ? 'primary' : 'danger'}
						loading={busy}
						onclick={() => decide(a.action, a.reason)}
						data-testid="decide-{a.action}"
					>
						{a.label}
					</Button>
				{/each}
				<Button
					type="button"
					variant="secondary"
					loading={busy}
					onclick={() => decideLocation('approve')}
					data-testid="location-approve"
				>
					Setujui lokasi baru
				</Button>
				<Button
					type="button"
					variant="secondary"
					loading={busy}
					onclick={() => decideLocation('reject')}
					data-testid="location-reject"
				>
					Tolak lokasi baru
				</Button>
			</div>
		</section>
	{:else}
		<p class="text-sm" data-testid="read-only">Peran Anda hanya dapat melihat toko.</p>
	{/if}
{/if}

{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}

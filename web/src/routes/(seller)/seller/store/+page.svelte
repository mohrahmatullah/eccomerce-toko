<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		getMyStore,
		requestLocationChange,
		setOpen,
		setRadius,
		type MyStore
	} from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const label = {
		PENDING_REVIEW: 'Menunggu tinjauan',
		ACTIVE: 'Aktif',
		REJECTED: 'Ditolak',
		SUSPENDED: 'Ditangguhkan'
	} as const;

	let store = $state<MyStore | null>(null);
	let loading = $state(true);
	let error = $state('');
	let notice = $state('');
	let radius = $state('');
	let lat = $state('');
	let lng = $state('');
	let busy = $state(false);

	async function load() {
		try {
			store = await getMyStore();
			radius = String(store.delivery_radius_m);
		} catch (e) {
			if (e instanceof ApiError && e.status === 404)
				await goto(resolve('/(seller)/seller/register'));
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	async function run(action: () => Promise<unknown>, done: string) {
		error = '';
		notice = '';
		busy = true;
		try {
			await action();
			notice = done;
			await load();
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}

	onMount(load);
</script>

<svelte:head><title>Toko saya · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Toko saya</h1>

{#if loading}
	<p>Memuat…</p>
{:else if store}
	<div class="flex items-center justify-between">
		<span class="font-semibold" data-testid="store-name">{store.name}</span>
		<StatusBadge
			testid="store-status"
			label={label[store.status]}
			tone={store.status === 'ACTIVE'
				? 'success'
				: store.status === 'PENDING_REVIEW'
					? 'warning'
					: 'danger'}
		/>
	</div>
	{#if store.status_reason}<p class="text-sm" data-testid="store-reason">
			Alasan: {store.status_reason}
		</p>{/if}
	{#if store.offline && store.status === 'ACTIVE'}
		<p class="text-sm" data-testid="store-offline">
			Toko terlihat offline. Buka aplikasi penjual agar pesanan masuk.
		</p>
	{/if}

	{#if store.auto_closed}
		<p class="text-sm" data-testid="store-auto-closed">
			Toko ditutup otomatis karena pesanan tidak direspons. Buka kembali bila siap.
		</p>
	{/if}

	{#if store.status === 'ACTIVE'}
		<section class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card">
			<h2 class="font-semibold">Buka atau tutup</h2>
			<p class="text-sm" data-testid="store-open-state">
				{store.open_effective ? 'Toko sedang buka.' : 'Toko sedang tutup.'}
			</p>
			<Button
				type="button"
				variant="secondary"
				loading={busy}
				onclick={() => run(() => setOpen(!store!.open_manual), 'Status buka diperbarui.')}
				data-testid="store-toggle-open"
			>
				{store.open_manual ? 'Tutup toko' : 'Buka toko'}
			</Button>
		</section>

		<section class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card">
			<h2 class="font-semibold">Radius antar</h2>
			<Input id="store-radius" label="Meter" inputmode="numeric" bind:value={radius} />
			<Button
				type="button"
				variant="secondary"
				loading={busy}
				onclick={() => run(() => setRadius(Number(radius)), 'Radius disimpan.')}
				data-testid="store-radius-save"
			>
				Simpan radius
			</Button>
		</section>

		<section class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card">
			<h2 class="font-semibold">Ubah lokasi</h2>
			{#if store.location_pending}
				<p class="text-sm" data-testid="store-location-pending">Menunggu persetujuan.</p>
			{:else}
				<Input id="store-lat" label="Lintang" inputmode="decimal" bind:value={lat} />
				<Input id="store-lng" label="Bujur" inputmode="decimal" bind:value={lng} />
				<Button
					type="button"
					variant="secondary"
					loading={busy}
					disabled={!lat || !lng}
					onclick={() =>
						run(
							() => requestLocationChange(Number(lat), Number(lng)),
							'Permintaan lokasi dikirim.'
						)}
					data-testid="store-location-submit"
				>
					Ajukan lokasi baru
				</Button>
			{/if}
		</section>
	{:else if store.status === 'PENDING_REVIEW'}
		<p data-testid="store-pending">Pendaftaran Anda sedang ditinjau admin.</p>
	{/if}
{/if}

{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if error}<ErrorBanner message={error} />{/if}

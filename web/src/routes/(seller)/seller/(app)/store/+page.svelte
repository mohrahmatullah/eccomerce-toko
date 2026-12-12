<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		getMyStore,
		requestLocationChange,
		setDeliveryFee,
		setOpen,
		setRadius,
		type FeeMode,
		type MyStore
	} from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import LinkButton from '#lib/components/ui/LinkButton.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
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
	let feeMode = $state('FLAT');
	let feeFlat = $state('');
	let tiers = $state<Array<{ up_to_m: string; fee: string }>>([{ up_to_m: '', fee: '' }]);

	const feeOptions = [
		{ value: 'FREE', label: 'Gratis ongkir' },
		{ value: 'FLAT', label: 'Tarif tetap' },
		{ value: 'TIERED', label: 'Bertingkat menurut jarak' }
	];

	function saveFee() {
		const mode = feeMode as FeeMode;
		const body =
			mode === 'FLAT'
				? { fee_mode: mode, fee_flat: Number(feeFlat) }
				: mode === 'TIERED'
					? {
							fee_mode: mode,
							fee_tiers: tiers.map((t) => ({ up_to_m: Number(t.up_to_m), fee: Number(t.fee) }))
						}
					: { fee_mode: mode };
		return run(() => setDeliveryFee(body), 'Ongkir disimpan.');
	}

	async function load() {
		error = '';
		try {
			store = await getMyStore();
			radius = String(store.delivery_radius_m);
		} catch (e) {
			if (e instanceof ApiError && e.status === 404)
				await goto(resolve('/(seller)/seller/(auth)/register'));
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

<PageHeader title="Toko saya" sub="Status, jam buka, dan pengantaran" />

{#if error}<ErrorState message={error} onretry={load} />{/if}
{#if notice}<p role="status" class="rounded-button bg-primary-tint px-3 py-2 text-sm">
		{notice}
	</p>{/if}
{#if loading}
	<Skeleton variant="card" lines={3} />
{:else if store}
	<div class="flex items-center justify-between rounded-card bg-surface p-4 shadow-card">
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
		<div class="grid items-start gap-4 md:grid-cols-2" data-testid="store-settings">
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
				<h2 class="font-semibold">Ongkos kirim</h2>
				<Select
					id="store-fee-mode"
					label="Jenis tarif"
					options={feeOptions}
					bind:value={feeMode}
					data-testid="store-fee-mode"
				/>
				{#if feeMode === 'FLAT'}
					<Input
						id="store-fee-flat"
						label="Tarif (Rupiah)"
						inputmode="numeric"
						bind:value={feeFlat}
						data-testid="store-fee-flat"
					/>
				{:else if feeMode === 'TIERED'}
					{#each tiers as t, n (n)}
						<div class="grid grid-cols-2 gap-2" data-testid="store-fee-tier">
							<Input
								id="store-tier-m-{n}"
								label="Sampai (meter)"
								inputmode="numeric"
								bind:value={t.up_to_m}
							/>
							<Input
								id="store-tier-fee-{n}"
								label="Tarif (Rupiah)"
								inputmode="numeric"
								bind:value={t.fee}
							/>
						</div>
					{/each}
					<Button
						type="button"
						variant="secondary"
						disabled={tiers.length >= 10}
						onclick={() => (tiers = [...tiers, { up_to_m: '', fee: '' }])}
						data-testid="store-fee-add-tier"
					>
						Tambah tingkat
					</Button>
				{/if}
				<Button
					type="button"
					variant="secondary"
					loading={busy}
					onclick={saveFee}
					data-testid="store-fee-save"
				>
					Simpan ongkir
				</Button>
			</section>

			<section class="flex flex-col gap-2 rounded-card bg-surface p-4 shadow-card">
				<h2 class="font-semibold">Ubah lokasi</h2>
				{#if store.location_pending}
					<p
						class="inline-flex items-center gap-2 rounded-button bg-warning-soft px-3 py-2 text-sm font-medium"
						data-testid="store-location-pending"
					>
						<span class="size-2 rounded-chip bg-warning" aria-hidden="true"></span>Menunggu
						persetujuan.
					</p>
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
		</div>
	{:else if store.status === 'REJECTED'}
		<div>
			<LinkButton href={resolve('/(seller)/seller/(auth)/register')} data-testid="store-resubmit">
				Perbaiki dan kirim ulang
			</LinkButton>
		</div>
	{:else if store.status === 'PENDING_REVIEW'}
		<p data-testid="store-pending">Pendaftaran Anda sedang ditinjau admin.</p>
	{/if}
{/if}

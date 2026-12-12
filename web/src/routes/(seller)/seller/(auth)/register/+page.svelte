<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { getDraft, saveDraft, submitOnboarding, uploadMedia } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Textarea from '#lib/components/ui/Textarea.svelte';
	import { messageOf } from '#lib/errors.ts';
	import { validNik, validStoreName } from '#lib/utils/validation.ts';

	const STEPS = ['Profil toko', 'Lokasi dan radius', 'Dokumen KYC', 'Tinjau dan kirim'];

	let step = $state(1);
	let name = $state('');
	let description = $state('');
	let addressText = $state('');
	let lat = $state('');
	let lng = $state('');
	let radius = $state('1500');
	let nik = $state('');
	let accept = $state(false);
	let files = $state<{ ktp?: File; selfie?: File; front?: File }>({});
	let errors = $state<Record<string, string>>({});
	let error = $state('');
	let busy = $state(false);

	const point = () => ({ lat: Number(lat), lng: Number(lng) });

	function validate(s: number): Record<string, string> {
		const e: Record<string, string> = {};
		if (s === 1) {
			if (!validStoreName(name)) e.name = 'Nama toko 3 sampai 60 karakter.';
			if (!addressText.trim()) e.address = 'Alamat wajib diisi.';
		}
		if (s === 2) {
			const p = point();
			if (!lat || !lng || !Number.isFinite(p.lat) || !Number.isFinite(p.lng))
				e.location = 'Isi lintang dan bujur.';
			else if (Math.abs(p.lat) > 90 || Math.abs(p.lng) > 180)
				e.location = 'Koordinat di luar rentang.';
			if (!Number.isInteger(Number(radius)) || Number(radius) <= 0)
				e.radius = 'Radius harus bilangan bulat.';
		}
		if (s === 3) {
			if (!validNik(nik)) e.nik = 'NIK tidak valid (16 digit).';
			if (!files.ktp) e.ktp = 'Foto KTP wajib.';
			if (!files.selfie) e.selfie = 'Selfie dengan KTP wajib.';
			if (!files.front) e.front = 'Foto depan toko wajib.';
		}
		if (s === 4 && !accept) e.accept = 'Setujui syarat kemitraan untuk melanjutkan.';
		return e;
	}

	/** Draft tidak menyimpan NIK maupun berkas (data sensitif tetap di perangkat sampai dikirim). */
	const draftData = () => ({
		name,
		description,
		address_text: addressText,
		lat,
		lng,
		radius
	});

	async function next() {
		error = '';
		errors = validate(step);
		if (Object.keys(errors).length) return;
		busy = true;
		try {
			if (step < 4) {
				await saveDraft({ step: step + 1, data: draftData() });
				step += 1;
			} else {
				await submit();
			}
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}

	async function submit() {
		const [ktp, selfie_ktp, store_front] = await Promise.all([
			uploadMedia(files.ktp!, 'KTP'),
			uploadMedia(files.selfie!, 'SELFIE'),
			uploadMedia(files.front!, 'STORE')
		]);
		try {
			await submitOnboarding({
				name: name.trim(),
				description,
				address_text: addressText.trim(),
				location: point(),
				radius_m: Number(radius),
				ktp_nik: nik,
				media: { ktp, selfie_ktp, store_front },
				accept_partner_terms: accept
			});
		} catch (e) {
			if (e instanceof ApiError && e.details.length) {
				// Server menolak per-kolom: tampilkan pesan id-ID di langkah terkait.
				error = e.message;
				return;
			}
			throw e;
		}
		await goto(resolve('/(seller)/seller/(app)/store'));
	}

	const pick = (key: 'ktp' | 'selfie' | 'front') => (e: Event) => {
		files[key] = (e.currentTarget as HTMLInputElement).files?.[0];
	};

	onMount(async () => {
		try {
			const d = await getDraft();
			if (d) {
				const x = d.data as Record<string, string>;
				name = x.name ?? '';
				description = x.description ?? '';
				addressText = x.address_text ?? '';
				lat = x.lat ?? '';
				lng = x.lng ?? '';
				radius = x.radius ?? '1500';
				step = Math.min(Math.max(d.step, 1), 3);
			}
		} catch {
			// tanpa draft: mulai dari langkah 1
		}
	});
</script>

<svelte:head><title>Daftar toko · DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Daftar toko</h1>
<p class="text-sm" data-testid="reg-progress" aria-live="polite">
	Langkah {step} dari 4: {STEPS[step - 1]}
</p>

<form
	class="flex flex-col gap-3"
	onsubmit={(e) => {
		e.preventDefault();
		next();
	}}
>
	{#if step === 1}
		<Input
			id="reg-name"
			label="Nama toko"
			bind:value={name}
			error={errors.name}
			data-testid="reg-name"
		/>
		<Textarea id="reg-desc" label="Deskripsi" bind:value={description} />
		<Textarea id="reg-address" label="Alamat" bind:value={addressText} error={errors.address} />
	{:else if step === 2}
		<Input
			id="reg-lat"
			label="Lintang"
			inputmode="decimal"
			bind:value={lat}
			error={errors.location}
		/>
		<Input id="reg-lng" label="Bujur" inputmode="decimal" bind:value={lng} />
		<Input
			id="reg-radius"
			label="Radius antar (meter)"
			inputmode="numeric"
			bind:value={radius}
			error={errors.radius}
		/>
	{:else if step === 3}
		<Input
			id="reg-nik"
			label="NIK pemilik"
			inputmode="numeric"
			maxlength={16}
			bind:value={nik}
			error={errors.nik}
			data-testid="reg-nik"
		/>
		<label class="flex flex-col gap-1 text-sm font-medium" for="reg-ktp">
			Foto KTP
			<input
				id="reg-ktp"
				type="file"
				accept="image/jpeg,image/png,image/webp"
				onchange={pick('ktp')}
			/>
			{#if errors.ktp}<span class="text-danger">{errors.ktp}</span>{/if}
		</label>
		<label class="flex flex-col gap-1 text-sm font-medium" for="reg-selfie">
			Selfie dengan KTP
			<input
				id="reg-selfie"
				type="file"
				accept="image/jpeg,image/png,image/webp"
				onchange={pick('selfie')}
			/>
			{#if errors.selfie}<span class="text-danger">{errors.selfie}</span>{/if}
		</label>
		<label class="flex flex-col gap-1 text-sm font-medium" for="reg-front">
			Foto depan toko
			<input
				id="reg-front"
				type="file"
				accept="image/jpeg,image/png,image/webp"
				onchange={pick('front')}
			/>
			{#if errors.front}<span class="text-danger">{errors.front}</span>{/if}
		</label>
	{:else}
		<dl class="grid grid-cols-2 gap-2 rounded-card bg-surface p-4 text-sm shadow-card">
			<dt>Nama</dt>
			<dd>{name}</dd>
			<dt>Alamat</dt>
			<dd>{addressText}</dd>
			<dt>Radius</dt>
			<dd>{radius} m</dd>
			<dt>NIK</dt>
			<dd>•••• •••• •••• {nik.slice(-4)}</dd>
		</dl>
		<label class="flex items-center gap-2 text-sm" for="reg-accept">
			<input id="reg-accept" type="checkbox" bind:checked={accept} />
			Saya menyetujui syarat kemitraan.
		</label>
		{#if errors.accept}<p class="text-sm text-danger">{errors.accept}</p>{/if}
	{/if}

	{#if error}<ErrorBanner message={error} />{/if}

	<div class="flex gap-2">
		{#if step > 1}
			<Button type="button" variant="secondary" onclick={() => (step -= 1)}>Kembali</Button>
		{/if}
		<Button type="submit" variant="cta" loading={busy} data-testid="reg-next">
			{step === 4 ? 'Kirim pendaftaran' : 'Lanjut'}
		</Button>
	</div>
</form>

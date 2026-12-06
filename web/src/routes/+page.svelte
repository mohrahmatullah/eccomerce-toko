<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import Logo from '#lib/components/common/Logo.svelte';
	import Faq from '#lib/components/landing/Faq.svelte';
	import StatTile from '#lib/components/landing/StatTile.svelte';
	import Stepper from '#lib/components/landing/Stepper.svelte';

	// URL Play Store diisi owner lewat PUBLIC_PLAY_STORE_SELLER_URL [VERIFY].
	const playStore = import.meta.env.VITE_PLAY_STORE_SELLER_URL || '#unduh-apk';
	const title = 'DariDanKe untuk Penjual: jualan ke tetangga sekitar';
	const desc =
		'Buka toko online di lingkungan Anda. Antar sendiri, terima tunai, tanpa potongan transaksi.';

	const perks = [
		{ t: 'Pembeli di sekitar Anda', d: 'Toko Anda muncul untuk pembeli dalam radius antar Anda.' },
		{ t: 'Antar sendiri', d: 'Anda yang mengantar, ongkir dan jangkauan Anda yang atur.' },
		{ t: 'Terima tunai', d: 'Pembeli bayar di tempat. Platform tidak memegang uang Anda.' },
		{ t: 'Serah-terima aman', d: 'PIN dari pembeli memastikan barang sampai dan dibayar.' }
	];
	const steps = [
		{ title: 'Daftar dan lengkapi toko', text: 'Isi data toko dan unggah dokumen verifikasi.' },
		{ title: 'Tambah produk', text: 'Foto, harga, dan stok produk Anda.' },
		{ title: 'Terima pesanan', text: 'Notifikasi masuk, terima dalam beberapa menit.' },
		{ title: 'Antar dan terima tunai', text: 'Antar ke pembeli, minta PIN, terima uang.' }
	];
	const faq = [
		{
			q: 'Berapa biayanya?',
			a: 'Pendaftaran gratis. Pembayaran dilakukan tunai antara Anda dan pembeli.'
		},
		{ q: 'Siapa yang mengantar?', a: 'Anda sendiri, di dalam radius antar yang Anda pilih.' },
		{
			q: 'Bagaimana uang saya aman?',
			a: 'Pembeli membayar langsung saat barang diterima dan diperiksa.'
		},
		{
			q: 'Apakah ada aplikasinya?',
			a: 'Ada: aplikasi Android atau versi web yang bisa dipasang di layar utama.'
		}
	];

	let stats = $state<{ active_stores: number; completed_orders: number } | null>(null);
	onMount(() => {
		void (async () => {
			try {
				const r = await fetch('/api/v1/public/stats');
				if (!r.ok) return;
				const d = (await r.json()).data;
				if (typeof d?.active_stores === 'number' && typeof d?.completed_orders === 'number')
					stats = d;
			} catch {
				// Statistik gagal: bagian disembunyikan tanpa pesan galat.
			}
		})();
	});
</script>

<svelte:head>
	<title>{title}</title>
	<meta name="description" content={desc} />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={desc} />
	<meta property="og:type" content="website" />
	<meta property="og:locale" content="id_ID" />
	<meta name="theme-color" content="#047857" />
	<link rel="manifest" href="/manifest.webmanifest" />
</svelte:head>

<header class="mx-auto flex max-w-3xl items-center justify-between p-4">
	<Logo />
	<a
		class="font-semibold text-primary underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/login')}
	>
		Masuk
	</a>
</header>

<main class="mx-auto flex max-w-3xl flex-col gap-8 p-4 pb-28">
	<section class="flex flex-col gap-3" data-testid="landing-hero">
		<h1 class="text-3xl font-bold leading-tight">
			Jualan ke tetangga sekitar, antar sendiri, terima tunai
		</h1>
		<p class="text-muted">{desc}</p>
	</section>

	<section aria-labelledby="perks-h" class="flex flex-col gap-3" data-testid="landing-perks">
		<h2 id="perks-h" class="text-xl font-semibold">Kenapa DariDanKe</h2>
		<ul class="grid gap-3 sm:grid-cols-2">
			{#each perks as p (p.t)}
				<li class="rounded-card bg-surface p-4 shadow-card">
					<strong class="block">{p.t}</strong><span class="text-muted">{p.d}</span>
				</li>
			{/each}
		</ul>
	</section>

	<section aria-labelledby="how-h" class="flex flex-col gap-3">
		<h2 id="how-h" class="text-xl font-semibold">Cara kerja</h2>
		<Stepper {steps} />
	</section>

	<section aria-labelledby="radius-h" class="flex flex-col items-center gap-2">
		<h2 id="radius-h" class="text-xl font-semibold">Jangkauan sesuai pilihan Anda</h2>
		<svg viewBox="0 0 200 200" class="w-48" role="img" aria-label="Ilustrasi radius antar">
			<circle cx="100" cy="100" r="90" fill="currentColor" class="text-primary-tint" />
			<circle cx="100" cy="100" r="60" fill="currentColor" class="text-primary-soft" />
			<circle cx="100" cy="100" r="30" fill="currentColor" class="text-primary" />
			<circle cx="100" cy="100" r="6" fill="currentColor" class="text-primary-fg" />
		</svg>
	</section>

	{#if stats}
		<section aria-label="Statistik" class="grid grid-cols-2 gap-3" data-testid="landing-stats">
			<StatTile label="Toko aktif" value={stats.active_stores} testid="stat-stores" />
			<StatTile label="Pesanan selesai" value={stats.completed_orders} testid="stat-orders" />
		</section>
	{/if}

	<section aria-labelledby="faq-h" class="flex flex-col gap-3">
		<h2 id="faq-h" class="text-xl font-semibold">Pertanyaan umum</h2>
		<Faq items={faq} />
	</section>

	<section id="unduh-apk" class="flex flex-col gap-2">
		<!-- eslint-disable svelte/no-navigation-without-resolve -- URL Play Store eksternal dari konfigurasi -->
		<a
			class="text-primary underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			href={playStore}
			data-testid="landing-apk-link"
		>
			Unduh APK Penjual (Play Store)
		</a>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		<a
			class="text-primary underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			href={resolve('/(seller)/seller/login')}
			data-testid="landing-web-link"
		>
			Gunakan versi web
		</a>
	</section>
</main>

<nav
	class="fixed inset-x-0 bottom-0 flex gap-2 bg-surface p-3 shadow-card"
	aria-label="Mulai berjualan"
	data-testid="landing-sticky-cta"
>
	<a
		class="inline-flex min-h-button flex-1 items-center justify-center rounded-button bg-accent px-4 font-semibold text-accent-fg hover:bg-accent/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/register')}
		data-testid="landing-cta-register"
	>
		Daftar Sekarang
	</a>
	<a
		class="inline-flex min-h-button flex-1 items-center justify-center rounded-button border border-border bg-surface px-4 font-semibold text-foreground hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		href={resolve('/(seller)/seller/login')}
		data-testid="landing-cta-login"
	>
		Masuk
	</a>
</nav>

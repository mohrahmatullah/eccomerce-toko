<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { ApiError } from '#lib/api/client.ts';
	import {
		listNotifications,
		markNotificationRead,
		subscribeWebPush,
		type NotificationRow
	} from '#lib/api/seller.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import EmptyState from '#lib/components/ui/EmptyState.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	const SOUND_KEY = 'ddk_notif_sound';
	let rows = $state<NotificationRow[]>([]);
	let loading = $state(true);
	let error = $state('');
	let forbidden = $state(false);
	let sound = $state(true);
	let hint = $state('');
	let timer: ReturnType<typeof setInterval> | undefined;

	async function load(silent = false) {
		error = silent ? error : '';
		try {
			rows = await listNotifications();
		} catch (e) {
			if (
				(e instanceof ApiError && e.status === 403) ||
				(e instanceof ApiError && e.status === 401 && localStorage.getItem('ddk_admin_role'))
			) {
				forbidden = true;
				clearInterval(timer);
			} else if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else if (!silent) error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		sound = localStorage.getItem(SOUND_KEY) !== 'off';
		void load();
		timer = setInterval(() => void load(true), 30_000); // polling 30 dtk [DERIVED]
		return () => clearInterval(timer);
	});

	function toggleSound() {
		sound = !sound;
		localStorage.setItem(SOUND_KEY, sound ? 'on' : 'off');
	}

	async function read(n: NotificationRow) {
		if (n.read) return;
		try {
			await markNotificationRead(n.id);
			rows = rows.map((r) => (r.id === n.id ? { ...r, read: true } : r));
		} catch (e) {
			error = messageOf(e);
		}
	}

	function b64urlToBytes(s: string): Uint8Array<ArrayBuffer> {
		const pad = '='.repeat((4 - (s.length % 4)) % 4);
		const raw = atob((s + pad).replace(/-/g, '+').replace(/_/g, '/'));
		return Uint8Array.from(raw, (c) => c.charCodeAt(0));
	}
	const b64url = (buf: ArrayBuffer | null) =>
		buf
			? btoa(String.fromCharCode(...new Uint8Array(buf)))
					.replace(/\+/g, '-')
					.replace(/\//g, '_')
					.replace(/=+$/, '')
			: '';

	async function enablePush() {
		hint = '';
		error = '';
		if (typeof Notification === 'undefined' || !('serviceWorker' in navigator)) {
			hint = 'Browser ini tidak mendukung notifikasi web.';
			return;
		}
		const perm = await Notification.requestPermission();
		if (perm !== 'granted') {
			hint = 'Izin notifikasi ditolak. Aktifkan lewat pengaturan situs di browser Anda.';
			return;
		}
		const key = import.meta.env.VITE_VAPID_PUBLIC_KEY;
		if (!key) {
			hint = 'Notifikasi web belum dikonfigurasi di server.';
			return;
		}
		try {
			const reg = await navigator.serviceWorker.ready;
			const sub = await reg.pushManager.subscribe({
				userVisibleOnly: true,
				applicationServerKey: b64urlToBytes(key)
			});
			await subscribeWebPush(sub.endpoint, {
				p256dh: b64url(sub.getKey('p256dh')),
				auth: b64url(sub.getKey('auth'))
			});
			hint = 'Notifikasi web aktif.';
		} catch (e) {
			error = messageOf(e);
		}
	}
	const when = (iso: string) =>
		new Date(iso).toLocaleString('id-ID', {
			dateStyle: 'medium',
			timeStyle: 'short',
			timeZone: 'Asia/Jakarta'
		});
</script>

<svelte:head><title>Notifikasi · Penjual DariDanKe</title></svelte:head>

<PageHeader title="Notifikasi" sub="Pemberitahuan pesanan dan toko" />
{#if error}<ErrorState message={error} onretry={() => load()} />{/if}
{#if forbidden}
	<p role="alert" data-testid="notifications-forbidden">Sesi tidak berlaku untuk aplikasi ini.</p>
{:else}
	<div class="flex flex-wrap items-center gap-3">
		<label class="flex min-h-touch items-center gap-2">
			<input type="checkbox" checked={sound} onchange={toggleSound} data-testid="sound-toggle" />
			Suara notifikasi
		</label>
		<Button variant="secondary" onclick={enablePush} data-testid="enable-push">
			Aktifkan notifikasi
		</Button>
	</div>
	{#if hint}<p role="status" data-testid="push-hint">{hint}</p>{/if}
	{#if loading}
		<Skeleton variant="card" lines={3} />
	{:else if rows.length === 0}
		{#if !error}
			<EmptyState
				testid="notifications-empty"
				title="Belum ada notifikasi"
				message="Pesanan baru dan kabar toko muncul di sini."
			/>
		{/if}
	{:else}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3" data-testid="notifications-list">
			{#each rows as n (n.id)}
				<li
					class="flex min-w-0 flex-col gap-2 rounded-card bg-surface p-4 shadow-card"
					data-testid="notification-item"
					data-read={n.read}
				>
					<div class="flex items-start justify-between gap-3">
						<span class={n.read ? 'text-muted' : 'font-semibold'}>{n.title}</span>
						{#if n.read}
							<StatusBadge label="Dibaca" tone="neutral" testid="notification-read" />
						{:else}
							<StatusBadge label="Baru" tone="info" testid="notification-new" />
						{/if}
					</div>
					<span class="text-sm tabular-nums text-muted">{when(n.created_at)}</span>
					{#if !n.read}
						<div>
							<Button variant="secondary" onclick={() => read(n)} data-testid="notification-mark">
								Tandai dibaca
							</Button>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
{/if}

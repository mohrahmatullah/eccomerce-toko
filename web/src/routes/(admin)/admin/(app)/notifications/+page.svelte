<script lang="ts">
	import { onMount } from 'svelte';
	import {
		adminRole,
		canRetry,
		listNotifications,
		notificationHealth,
		retryNotification,
		type NotificationChannel,
		type NotificationFilter,
		type NotificationHealth,
		type NotificationRow,
		type NotificationStatus
	} from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import { messageOf } from '#lib/errors.ts';

	const STATUS: Record<
		NotificationStatus,
		{ label: string; tone: 'success' | 'warning' | 'danger' | 'neutral' }
	> = {
		QUEUED: { label: 'Antre', tone: 'warning' },
		SENDING: { label: 'Mengirim', tone: 'warning' },
		SENT: { label: 'Terkirim', tone: 'success' },
		DELIVERED: { label: 'Sampai', tone: 'success' },
		READ: { label: 'Dibaca', tone: 'success' },
		FAILED: { label: 'Gagal', tone: 'danger' },
		CANCELLED: { label: 'Dibatalkan', tone: 'neutral' }
	};
	const statusOptions = [
		{ value: '', label: 'Semua' },
		...Object.entries(STATUS).map(([value, s]) => ({ value, label: s.label }))
	];
	const channelOptions = [
		{ value: '', label: 'Semua' },
		{ value: 'WHATSAPP', label: 'WhatsApp' },
		{ value: 'FCM', label: 'FCM' },
		{ value: 'WEBPUSH', label: 'Web push' },
		{ value: 'SMS', label: 'SMS' }
	];

	const fmt = new Intl.DateTimeFormat('id-ID', {
		dateStyle: 'medium',
		timeStyle: 'short',
		timeZone: 'Asia/Jakarta'
	});
	const when = (iso: string | null) => (iso ? fmt.format(new Date(iso)) : '-');
	const percent = (r: number) => `${Math.round(r * 100)}%`;

	let status = $state('');
	let channel = $state('');
	let orderId = $state('');
	let phone = $state('');

	let rows = $state<NotificationRow[]>([]);
	let nextCursor = $state<string | null>(null);
	let health = $state<NotificationHealth | null>(null);
	let loading = $state(true);
	let error = $state('');
	let retrying = $state<string | null>(null);
	let mayRetry = $state(false);

	function currentFilter(): NotificationFilter {
		const f: NotificationFilter = {};
		if (status) f.status = status as NotificationStatus;
		if (channel) f.channel = channel as NotificationChannel;
		if (orderId.trim()) f.order_id = orderId.trim();
		if (phone.trim()) f.phone = phone.trim();
		return f;
	}

	async function load(append = false) {
		error = '';
		loading = true;
		try {
			const f = currentFilter();
			if (append && nextCursor) f.cursor = nextCursor;
			const r = await listNotifications(f);
			rows = append ? [...rows, ...r.rows] : r.rows;
			nextCursor = r.nextCursor;
		} catch (e) {
			error = messageOf(e);
		} finally {
			loading = false;
		}
	}

	async function retry(id: string) {
		error = '';
		retrying = id;
		try {
			const r = await retryNotification(id);
			rows = rows.map((n) =>
				n.id === id ? { ...n, status: r.status, error_code: null, error_detail: null } : n
			);
		} catch (e) {
			error = messageOf(e);
		} finally {
			retrying = null;
		}
	}

	onMount(() => {
		mayRetry = canRetry(adminRole());
		void load();
		notificationHealth()
			.then((h) => (health = h))
			.catch((e) => (error = messageOf(e)));
	});
</script>

<svelte:head><title>Notifikasi · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Notifikasi</h1>

{#if health}
	<section
		class="grid grid-cols-1 gap-4 rounded-card border border-border-admin bg-surface p-4 md:grid-cols-3"
		aria-label="Kesehatan gateway"
		data-testid="health-card"
	>
		<div>
			<p class="text-sm text-muted">Antrean</p>
			<p class="text-xl font-semibold" data-testid="health-queue">{health.queue_depth}</p>
		</div>
		<div>
			<p class="text-sm text-muted">Gagal</p>
			<p class="text-xl font-semibold" data-testid="health-failed">{health.failed_count}</p>
		</div>
		<div>
			<p class="text-sm text-muted">Rasio gagal WhatsApp</p>
			<p class="text-xl font-semibold" data-testid="health-ratio">
				{percent(health.wa_failure_ratio)}
			</p>
		</div>
	</section>
	{#if health.degraded}
		<div
			role="alert"
			class="rounded-button bg-warning-soft px-3 py-2 text-sm text-foreground"
			data-testid="health-degraded"
		>
			Gateway WhatsApp terdegradasi. Pesan WhatsApp tertunda; notifikasi FCM tetap berjalan.
		</div>
	{/if}
{/if}

<form
	class="grid grid-cols-1 items-end gap-4 rounded-card border border-border-admin bg-surface p-4 md:grid-cols-2 xl:grid-cols-5"
	onsubmit={(e) => {
		e.preventDefault();
		void load();
	}}
>
	<Select id="f-status" label="Status" bind:value={status} options={statusOptions} />
	<Select id="f-channel" label="Kanal" bind:value={channel} options={channelOptions} />
	<Input id="f-order" label="Pesanan" bind:value={orderId} placeholder="ID pesanan" />
	<Input id="f-phone" label="Nomor" type="tel" bind:value={phone} placeholder="08…" />
	<Button type="submit" {loading}>Terapkan</Button>
</form>

{#if error}<ErrorBanner message={error} testid="notif-error" />{/if}

<Table caption="Log notifikasi" testid="notif-table">
	{#snippet head()}
		<th class="px-3 font-medium">Waktu</th>
		<th class="px-3 font-medium">Kanal</th>
		<th class="px-3 font-medium">Tujuan</th>
		<th class="px-3 font-medium">Pesanan</th>
		<th class="px-3 font-medium">Templat</th>
		<th class="px-3 font-medium">Status</th>
		<th class="px-3 text-right font-medium">Percobaan</th>
		<th class="px-3 font-medium">Galat</th>
		<th class="px-3 font-medium"><span class="sr-only">Aksi</span></th>
	{/snippet}
	{#each rows as n (n.id)}
		<tr data-testid="notif-row">
			<td class="px-3">{when(n.created_at)}</td>
			<td class="px-3">{n.channel}</td>
			<td class="px-3">{n.to_address}</td>
			<td class="px-3">{n.order_code ?? '-'}</td>
			<td class="px-3">{n.template}</td>
			<td class="px-3">
				<StatusBadge label={STATUS[n.status].label} tone={STATUS[n.status].tone} />
			</td>
			<td class="px-3 text-right">{n.attempts}</td>
			<td class="px-3">
				{#if n.error_code}
					<span class="font-medium">{n.error_code}</span>
					{#if n.error_detail}<span class="block text-muted">{n.error_detail}</span>{/if}
				{:else}-{/if}
			</td>
			<td class="px-3">
				{#if mayRetry && n.status === 'FAILED'}
					<Button
						variant="secondary"
						loading={retrying === n.id}
						onclick={() => retry(n.id)}
						aria-label="Kirim ulang"
					>
						Kirim ulang
					</Button>
				{/if}
			</td>
		</tr>
	{/each}
</Table>

{#if !loading && rows.length === 0 && !error}
	<p class="text-sm text-muted">Belum ada notifikasi.</p>
{/if}

{#if nextCursor}
	<Button variant="secondary" {loading} onclick={() => load(true)}>Muat lagi</Button>
{/if}

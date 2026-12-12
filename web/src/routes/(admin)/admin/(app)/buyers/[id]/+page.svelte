<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		activateBuyer,
		blacklistBuyer,
		blockDevice,
		dateTime,
		getBuyer,
		resetStrikes,
		revokeBlacklist,
		rupiah,
		suspendBuyer,
		type BuyerDetail
	} from '#lib/api/console.ts';
	import { ApiError } from '#lib/api/client.ts';
	import { buyerStatus } from '#lib/components/admin/buyerStatus.ts';
	import ReasonDialog from '#lib/components/admin/ReasonDialog.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { messageOf } from '#lib/errors.ts';
	import { canManageUsers, isSuper } from '#lib/nav.ts';

	const id = $derived(page.params.id ?? '');
	const role = $derived((page.data as { role?: string | null }).role);
	let b = $state<BuyerDetail | null>(null);
	let error = $state('');
	let denied = $state(false);
	let dialogError = $state('');
	let busy = $state(false);
	type Dialog =
		| { kind: 'suspend' | 'activate' | 'blacklist' | 'revoke' | 'strikes' }
		| { kind: 'device'; deviceId: string };
	let dialog = $state<Dialog | null>(null);

	async function load() {
		error = '';
		try {
			b = await getBuyer(id);
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		}
	}
	onMount(load);

	const titles = {
		suspend: 'Tangguhkan akun',
		activate: 'Aktifkan akun',
		blacklist: 'Blacklist nomor',
		revoke: 'Cabut blacklist',
		strikes: 'Reset strike',
		device: 'Blokir perangkat'
	};
	const labels = {
		suspend: 'Tangguhkan',
		activate: 'Aktifkan',
		blacklist: 'Blacklist',
		revoke: 'Cabut',
		strikes: 'Reset',
		device: 'Blokir'
	};

	async function confirm(reason: string) {
		if (!dialog) return;
		busy = true;
		dialogError = '';
		try {
			const d = dialog;
			if (d.kind === 'suspend') await suspendBuyer(id, reason);
			else if (d.kind === 'activate') await activateBuyer(id, reason || undefined);
			else if (d.kind === 'blacklist') await blacklistBuyer(id, reason);
			else if (d.kind === 'revoke') await revokeBlacklist(id, reason);
			else if (d.kind === 'strikes') await resetStrikes(id, reason);
			else if (d.kind === 'device') await blockDevice(id, d.deviceId, reason);
			dialog = null;
			await load();
		} catch (e) {
			dialogError = messageOf(e);
		} finally {
			busy = false;
		}
	}
	const open = (d: Dialog) => {
		dialogError = '';
		dialog = d;
	};

	type Device = BuyerDetail['devices'][number];
	type BuyerOrder = BuyerDetail['orders'][number];
	const deviceCols: Column<Device>[] = [
		{ key: 'platform', label: 'Platform', value: (d) => d.platform },
		{ key: 'app', label: 'Aplikasi', value: (d) => d.app_pkg },
		{ key: 'seen', label: 'Terakhir aktif', value: (d) => dateTime(d.last_seen_at) },
		{
			key: 'status',
			label: 'Status',
			custom: true,
			value: (d) => (d.is_blocked ? 'Diblokir' : 'Normal')
		},
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];
	const orderCols: Column<BuyerOrder>[] = [
		{ key: 'code', label: 'Kode', value: (o) => o.order_code },
		{ key: 'status', label: 'Status', value: (o) => o.status },
		{ key: 'total', label: 'Total', kind: 'number', value: (o) => o.total_amount },
		{ key: 'created', label: 'Dibuat', value: (o) => dateTime(o.created_at) }
	];
</script>

<svelte:head><title>Detail pembeli · Admin DariDanKe</title></svelte:head>

<a class="text-sm text-primary hover:underline" href={resolve('/(admin)/admin/(app)/buyers')}>
	← Daftar pembeli
</a>
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	{#if error}<ErrorState message={error} onretry={load} />{/if}
	{#if b}
		{@const st = buyerStatus[b.status] ?? { label: b.status, tone: 'neutral' as const }}
		<div class="flex flex-wrap items-center gap-3">
			<h1 class="text-2xl font-semibold" data-testid="buyer-name">{b.full_name}</h1>
			<StatusBadge label={st.label} tone={st.tone} testid="buyer-status" />
			{#if b.blacklisted}<StatusBadge
					label="Nomor di-blacklist"
					tone="danger"
					testid="buyer-blacklisted"
				/>{/if}
		</div>
		<dl
			class="grid grid-cols-1 gap-3 rounded-card border border-border-admin bg-surface p-4 sm:grid-cols-3"
		>
			<div>
				<dt class="text-sm text-muted">Nomor</dt>
				<dd class="tabular-nums">{b.phone_e164 ?? '-'}</dd>
			</div>
			<div>
				<dt class="text-sm text-muted">Tingkat</dt>
				<dd>{b.trust ?? '-'}</dd>
			</div>
			<div>
				<dt class="text-sm text-muted">Pesanan selesai</dt>
				<dd class="tabular-nums">{b.completed_orders}</dd>
			</div>
			<div>
				<dt class="text-sm text-muted">Terdaftar</dt>
				<dd>{dateTime(b.created_at)}</dd>
			</div>
			{#if b.status_reason}
				<div class="sm:col-span-2">
					<dt class="text-sm text-muted">Alasan status</dt>
					<dd data-testid="buyer-status-reason">{b.status_reason}</dd>
				</div>
			{/if}
		</dl>

		{#if canManageUsers(role)}
			<div class="flex flex-wrap gap-2" data-testid="buyer-actions">
				{#if b.status === 'ACTIVE'}
					<Button
						variant="danger"
						onclick={() => open({ kind: 'suspend' })}
						data-testid="buyer-suspend"
					>
						Suspend
					</Button>
				{/if}
				{#if b.status === 'SUSPENDED'}
					<Button onclick={() => open({ kind: 'activate' })} data-testid="buyer-activate">
						Aktifkan
					</Button>
				{/if}
				{#if b.blacklisted}
					<Button
						variant="secondary"
						onclick={() => open({ kind: 'revoke' })}
						data-testid="buyer-revoke"
					>
						Cabut blacklist
					</Button>
				{:else}
					<Button
						variant="danger"
						onclick={() => open({ kind: 'blacklist' })}
						data-testid="buyer-blacklist"
					>
						Blacklist
					</Button>
				{/if}
				{#if isSuper(role)}
					<Button
						variant="secondary"
						onclick={() => open({ kind: 'strikes' })}
						data-testid="buyer-reset-strikes"
					>
						Reset strike
					</Button>
				{/if}
			</div>
		{/if}

		<h2 class="text-lg font-semibold">Perangkat</h2>
		<ResponsiveTable
			caption="Perangkat pembeli"
			testid="buyer-devices"
			rowTestid="device-row"
			columns={deviceCols}
			rows={b.devices}
			emptyTitle="Belum ada perangkat"
		>
			{#snippet cell(d, c)}
				{#if c.key === 'status'}
					{@render devBadge(d)}
				{:else}
					{@render devAction(d)}
				{/if}
			{/snippet}
			{#snippet card(d)}
				<div class="flex items-center justify-between gap-3">
					<span class="font-medium">{d.platform} · {d.app_pkg}</span>
					{@render devBadge(d)}
				</div>
				<p class="text-sm tabular-nums text-muted">Terakhir aktif {dateTime(d.last_seen_at)}</p>
				<div class="mt-2">{@render devAction(d)}</div>
			{/snippet}
		</ResponsiveTable>

		<h2 class="text-lg font-semibold">Pesanan terakhir</h2>
		{#if b.orders.length === 0}
			<p>Belum ada pesanan.</p>
		{:else}
			<ResponsiveTable
				caption="Pesanan terakhir"
				testid="buyer-orders"
				columns={orderCols}
				rows={b.orders}
			>
				{#snippet card(o)}
					<div class="flex items-center justify-between gap-3">
						<span class="font-medium tabular-nums">{o.order_code}</span>
						<span class="text-sm">{o.status}</span>
					</div>
					<p class="text-sm tabular-nums">{rupiah(o.total_amount)}</p>
					<p class="text-sm tabular-nums text-muted">{dateTime(o.created_at)}</p>
				{/snippet}
			</ResponsiveTable>
		{/if}

		<h2 class="text-lg font-semibold">Strike dan sengketa</h2>
		<p class="text-sm" data-testid="buyer-strike-count">
			Strike aktif: {b.strikes.filter((s) => s.active).length} · Sengketa dibuka: {b.disputes
				.length}
		</p>
	{:else if !error}
		<Skeleton variant="card" lines={3} />
	{/if}
{/if}

{#if dialog}
	<ReasonDialog
		title={titles[dialog.kind]}
		confirmLabel={labels[dialog.kind]}
		required={dialog.kind !== 'activate'}
		danger={dialog.kind !== 'activate'}
		error={dialogError}
		{busy}
		onconfirm={confirm}
		oncancel={() => (dialog = null)}
	/>
{/if}

{#snippet devBadge(d: BuyerDetail['devices'][number])}
	<StatusBadge
		label={d.is_blocked ? 'Diblokir' : 'Normal'}
		tone={d.is_blocked ? 'danger' : 'success'}
	/>
{/snippet}

{#snippet devAction(d: BuyerDetail['devices'][number])}
	{#if canManageUsers(role) && !d.is_blocked}
		<Button
			variant="secondary"
			onclick={() => open({ kind: 'device', deviceId: d.id })}
			data-testid="device-block"
		>
			Blokir
		</Button>
	{/if}
{/snippet}

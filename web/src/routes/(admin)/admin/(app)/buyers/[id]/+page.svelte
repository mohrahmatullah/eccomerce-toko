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
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import Table from '#lib/components/ui/Table.svelte';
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
	{#if error}<ErrorBanner message={error} />{/if}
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
		<Table caption="Perangkat pembeli" testid="buyer-devices">
			{#snippet head()}
				<th class="px-3">Platform</th><th class="px-3">Aplikasi</th><th class="px-3">
					Terakhir aktif
				</th>
				<th class="px-3">Status</th><th class="px-3"><span class="sr-only">Aksi</span></th>
			{/snippet}
			{#each b.devices as d (d.id)}
				<tr data-testid="device-row">
					<td class="px-3">{d.platform}</td>
					<td class="px-3">{d.app_pkg}</td>
					<td class="px-3">{dateTime(d.last_seen_at)}</td>
					<td class="px-3">
						<StatusBadge
							label={d.is_blocked ? 'Diblokir' : 'Normal'}
							tone={d.is_blocked ? 'danger' : 'success'}
						/>
					</td>
					<td class="px-3">
						{#if canManageUsers(role) && !d.is_blocked}
							<Button
								variant="secondary"
								onclick={() => open({ kind: 'device', deviceId: d.id })}
								data-testid="device-block"
							>
								Blokir
							</Button>
						{/if}
					</td>
				</tr>
			{/each}
		</Table>

		<h2 class="text-lg font-semibold">Pesanan terakhir</h2>
		{#if b.orders.length === 0}
			<p>Belum ada pesanan.</p>
		{:else}
			<Table caption="Pesanan terakhir" testid="buyer-orders">
				{#snippet head()}
					<th class="px-3">Kode</th><th class="px-3">Status</th><th class="px-3 text-right">
						Total
					</th><th class="px-3">Dibuat</th>
				{/snippet}
				{#each b.orders as o (o.id)}
					<tr>
						<td class="px-3 tabular-nums">{o.order_code}</td>
						<td class="px-3">{o.status}</td>
						<td class="px-3 text-right tabular-nums">{rupiah(o.total_amount)}</td>
						<td class="px-3">{dateTime(o.created_at)}</td>
					</tr>
				{/each}
			</Table>
		{/if}

		<h2 class="text-lg font-semibold">Strike dan sengketa</h2>
		<p class="text-sm" data-testid="buyer-strike-count">
			Strike aktif: {b.strikes.filter((s) => s.active).length} · Sengketa dibuka: {b.disputes
				.length}
		</p>
	{:else if !error}
		<p>Memuat…</p>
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

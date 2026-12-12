<script lang="ts">
	import { onMount } from 'svelte';
	import {
		changeAdminRole,
		createAdmin,
		deactivateAdmin,
		dateTime,
		listAdmins,
		needsReauth,
		resetAdmin2fa,
		type AdminAccount
	} from '#lib/api/console.ts';
	import { ApiError } from '#lib/api/client.ts';
	import Modal from '#lib/components/admin/Modal.svelte';
	import ReauthModal from '#lib/components/admin/ReauthModal.svelte';
	import ErrorBanner from '#lib/components/common/ErrorBanner.svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import Select from '#lib/components/ui/Select.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import type { Column } from '#lib/components/ui/dataTable.ts';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import ResponsiveTable from '#lib/components/ui/ResponsiveTable.svelte';
	import { messageOf } from '#lib/errors.ts';

	const roles = [
		{ value: 'OPS_ADMIN', label: 'Ops admin' },
		{ value: 'DISPUTE_MEDIATOR', label: 'Mediator sengketa' },
		{ value: 'SUPPORT_VIEWER', label: 'Support (baca saja)' },
		{ value: 'SUPER_ADMIN', label: 'Super admin' }
	];
	const roleLabel = (r: string | null) => roles.find((x) => x.value === r)?.label ?? r ?? '-';

	let rows = $state<AdminAccount[]>([]);
	let loading = $state(true);
	let error = $state('');
	let denied = $state(false);
	let creating = $state(false);
	let form = $state({ email: '', full_name: '', admin_role: 'OPS_ADMIN', password: '' });
	let formError = $state('');
	let confirmDeactivate = $state<AdminAccount | null>(null);
	let busy = $state(false);
	let reauthFor = $state<(() => Promise<void>) | null>(null);

	async function load() {
		error = '';
		try {
			rows = await listAdmins();
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);

	const columns: Column<AdminAccount>[] = [
		{ key: 'name', label: 'Nama', value: (a) => a.full_name },
		{ key: 'email', label: 'Email', value: (a) => a.email ?? '-' },
		{ key: 'role', label: 'Peran', custom: true, value: (a) => roleLabel(a.admin_role) },
		{ key: 'status', label: 'Status', custom: true, value: (a) => a.status },
		{ key: '2fa', label: '2FA', value: (a) => (a.totp_enabled ? 'Aktif' : 'Belum') },
		{ key: 'login', label: 'Login terakhir', custom: true, value: (a) => a.last_login_at ?? '' },
		{ key: 'action', label: 'Aksi', custom: true, value: () => '' }
	];

	async function guarded(
		action: () => Promise<void>,
		onError: (m: string) => void = (m) => (error = m)
	) {
		busy = true;
		error = '';
		try {
			await action();
		} catch (e) {
			if (needsReauth(e)) reauthFor = () => guarded(action, onError);
			else onError(messageOf(e));
		} finally {
			busy = false;
		}
	}
	async function afterVerified() {
		const a = reauthFor;
		reauthFor = null;
		await a?.();
	}

	const submitCreate = (e: SubmitEvent) => {
		e.preventDefault();
		formError = '';
		return guarded(
			async () => {
				await createAdmin(form);
				creating = false;
				form = { email: '', full_name: '', admin_role: 'OPS_ADMIN', password: '' };
				await load();
			},
			(m) => (formError = m)
		);
	};
	const deactivate = (a: AdminAccount) =>
		guarded(
			async () => {
				await deactivateAdmin(a.id);
				confirmDeactivate = null;
				await load();
			},
			(m) => {
				confirmDeactivate = null;
				error = m;
			}
		);
	const reset2fa = (a: AdminAccount) =>
		guarded(async () => {
			await resetAdmin2fa(a.id);
			await load();
		});
	const setRole = (a: AdminAccount, role: string) =>
		guarded(async () => {
			await changeAdminRole(a.id, role);
			await load();
		});
</script>

<svelte:head><title>Akun admin · Admin DariDanKe</title></svelte:head>

<PageHeader title="Akun admin" sub="Kelola peran dan keamanan akun admin">
	{#snippet actions()}
		{#if !denied}
			<Button onclick={() => (creating = true)} data-testid="admin-create">Tambah admin</Button>
		{/if}
	{/snippet}
</PageHeader>
{#if denied}
	<div role="alert" class="rounded-card border border-border-admin bg-surface p-4">
		Anda tidak memiliki izin untuk tindakan ini.
	</div>
{:else}
	<ResponsiveTable
		caption="Akun admin"
		testid="admin-accounts"
		rowTestid="admin-row"
		rowAttrs={(a) => ({ 'data-email': a.email ?? '' })}
		pageSize={200}
		{columns}
		{rows}
		{loading}
		{error}
		onretry={load}
		emptyTitle="Belum ada akun admin"
	>
		{#snippet cell(a, c)}
			{#if c.key === 'role'}
				{@render role(a)}
			{:else if c.key === 'status'}
				{@render badge(a)}
			{:else if c.key === 'login'}
				<span class="text-sm tabular-nums text-muted">{dateTime(a.last_login_at)}</span>
			{:else}
				{@render actions(a)}
			{/if}
		{/snippet}
		{#snippet card(a)}
			<div class="flex items-center justify-between gap-3">
				<span class="font-semibold">{a.full_name}</span>
				{@render badge(a)}
			</div>
			<p class="text-sm text-muted [overflow-wrap:anywhere]">{a.email}</p>
			<p class="text-sm">2FA: {a.totp_enabled ? 'Aktif' : 'Belum'}</p>
			<div class="mt-2">{@render role(a)}</div>
			<div class="mt-2">{@render actions(a)}</div>
		{/snippet}
	</ResponsiveTable>
{/if}

{#if creating}
	<Modal title="Tambah admin" testid="admin-create-dialog" onclose={() => (creating = false)}>
		<form class="flex flex-col gap-3" onsubmit={submitCreate}>
			{#if formError}<ErrorBanner message={formError} testid="admin-create-error" />{/if}
			<Input
				id="adm-email"
				label="Email"
				type="email"
				bind:value={form.email}
				required
				data-testid="admin-email"
			/>
			<Input
				id="adm-name"
				label="Nama lengkap"
				bind:value={form.full_name}
				required
				data-testid="admin-name"
			/>
			<Select id="adm-role" label="Peran" options={roles} bind:value={form.admin_role} />
			<Input
				id="adm-pass"
				label="Sandi awal (min. 8 karakter)"
				type="password"
				autocomplete="new-password"
				bind:value={form.password}
				required
				data-testid="admin-password"
			/>
			<div class="flex justify-end gap-2">
				<Button type="button" variant="secondary" onclick={() => (creating = false)}>Batal</Button>
				<Button type="submit" loading={busy} data-testid="admin-create-submit">Simpan</Button>
			</div>
		</form>
	</Modal>
{/if}

{#if confirmDeactivate}
	<Modal
		title="Nonaktifkan admin"
		testid="admin-deactivate-dialog"
		onclose={() => (confirmDeactivate = null)}
	>
		<p class="text-sm">Akun {confirmDeactivate.email} tidak akan dapat masuk lagi.</p>
		<div class="flex justify-end gap-2">
			<Button variant="secondary" onclick={() => (confirmDeactivate = null)}>Batal</Button>
			<Button
				variant="danger"
				loading={busy}
				onclick={() => confirmDeactivate && deactivate(confirmDeactivate)}
				data-testid="admin-deactivate-confirm"
			>
				Nonaktifkan
			</Button>
		</div>
	</Modal>
{/if}

{#if reauthFor}
	<ReauthModal onverified={afterVerified} oncancel={() => (reauthFor = null)} />
{/if}

{#snippet role(a: AdminAccount)}
	{#if a.status === 'ACTIVE'}
		<Select
			id="role-{a.id}"
			label="Peran {a.email}"
			options={roles}
			value={a.admin_role ?? ''}
			disabled={busy}
			onchange={(e) => setRole(a, e.currentTarget.value)}
		/>
	{:else}
		{roleLabel(a.admin_role)}
	{/if}
{/snippet}

{#snippet badge(a: AdminAccount)}
	<StatusBadge
		label={a.status === 'ACTIVE' ? 'Aktif' : 'Nonaktif'}
		tone={a.status === 'ACTIVE' ? 'success' : 'neutral'}
		testid="admin-status"
	/>
{/snippet}

{#snippet actions(a: AdminAccount)}
	{#if a.status === 'ACTIVE'}
		<div class="flex flex-wrap gap-2">
			<Button
				variant="secondary"
				disabled={busy}
				onclick={() => reset2fa(a)}
				data-testid="admin-reset-2fa"
			>
				Reset 2FA
			</Button>
			<Button
				variant="danger"
				disabled={busy}
				onclick={() => (confirmDeactivate = a)}
				data-testid="admin-deactivate"
			>
				Nonaktifkan
			</Button>
		</div>
	{/if}
{/snippet}

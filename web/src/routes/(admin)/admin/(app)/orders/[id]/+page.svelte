<script lang="ts">
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import {
		canForceCancel,
		forceCancelOrder,
		getAdminOrder,
		type AdminOrderDetail
	} from '#lib/api/admin.ts';
	import { ApiError } from '#lib/api/client.ts';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import Timeline from '#lib/components/orders/Timeline.svelte';
	import { rupiah, statusLabel, statusTone } from '#lib/components/orders/status.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Input from '#lib/components/ui/Input.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let order = $state<AdminOrderDetail | null>(null);
	let error = $state('');
	let denied = $state(false);
	let reason = $state('');
	let busy = $state(false);
	let role = $state<string | null>(null);
	const id = page.params.id ?? '';
	const cancellable = $derived(!!order && ['ACCEPTED', 'PREPARING'].includes(order.status));

	async function load() {
		error = '';
		try {
			order = await getAdminOrder(id);
		} catch (e) {
			if (e instanceof ApiError && e.status === 403) denied = true;
			else error = messageOf(e);
		}
	}
	async function cancel() {
		busy = true;
		error = '';
		try {
			await forceCancelOrder(id, reason.trim());
			reason = '';
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
			await load();
		}
	}
	onMount(() => {
		role = localStorage.getItem('ddk_admin_role');
		void load();
	});
</script>

<svelte:head><title>Detail pesanan · Admin DariDanKe</title></svelte:head>

<h1 class="text-2xl font-semibold">Detail pesanan</h1>
{#if denied}
	<div role="alert" class="rounded-card border border-border bg-surface p-4">
		Anda tidak berhak mengakses halaman ini.
	</div>
{:else}
	{#if error}<ErrorState message={error} onretry={load} testid="error-banner" />{/if}
	{#if order}
		<div class="flex items-center gap-3" data-testid="admin-order-detail">
			<span class="font-semibold">{order.order_code}</span>
			<StatusBadge
				label={statusLabel(order.status)}
				tone={statusTone(order.status)}
				testid="order-status"
			/>
			<span>{order.store.name} · {rupiah(order.total_amount)}</span>
		</div>
		<Timeline entries={order.timeline} />
		{#if cancellable && canForceCancel(role)}
			<div class="flex max-w-md flex-col gap-2">
				<Input id="fc-reason" label="Alasan batalkan paksa" bind:value={reason} maxlength={300} />
				<Button
					variant="danger"
					disabled={!reason.trim()}
					loading={busy}
					onclick={cancel}
					data-testid="force-cancel"
				>
					Batalkan paksa
				</Button>
			</div>
		{/if}
	{/if}
{/if}

<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { listDisputes, type DisputeRow } from '#lib/api/seller.ts';
	import { ApiError } from '#lib/api/client.ts';
	import {
		disputeLabel,
		disputeTone,
		reasonLabel,
		remaining
	} from '#lib/components/disputes/labels.ts';
	import { rupiah } from '#lib/components/orders/status.ts';
	import EmptyState from '#lib/components/ui/EmptyState.svelte';
	import ErrorState from '#lib/components/ui/ErrorState.svelte';
	import PageHeader from '#lib/components/ui/PageHeader.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import StatusBadge from '#lib/components/ui/StatusBadge.svelte';
	import { messageOf } from '#lib/errors.ts';

	let rows = $state<DisputeRow[]>([]);
	let loading = $state(true);
	let error = $state('');

	async function load() {
		error = '';
		try {
			rows = (await listDisputes()).rows;
		} catch (e) {
			if (e instanceof ApiError && e.status === 401)
				await goto(resolve('/(seller)/seller/(auth)/login'));
			else error = messageOf(e);
		} finally {
			loading = false;
		}
	}
	onMount(load);
</script>

<svelte:head><title>Komplain · Penjual DariDanKe</title></svelte:head>

<PageHeader title="Komplain" sub="Tanggapi komplain pembeli tepat waktu" />
{#if error}<ErrorState message={error} onretry={load} />{/if}
{#if loading}
	<Skeleton variant="card" lines={3} />
{:else if rows.length === 0}
	{#if !error}
		<EmptyState
			testid="disputes-empty"
			title="Belum ada komplain"
			message="Komplain dari pembeli akan muncul di sini."
		/>
	{/if}
{:else}
	<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3" data-testid="seller-disputes">
		{#each rows as d (d.id)}
			<li>
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- href dari resolve() -->
				<a
					href={resolve('/(seller)/seller/(app)/disputes/[id]', { id: d.id })}
					class="flex flex-col gap-1 rounded-card bg-surface p-4 shadow-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
					data-testid="dispute-row"
				>
					<span class="flex items-center justify-between gap-3">
						<span class="font-semibold">{d.order_code}</span>
						<StatusBadge label={disputeLabel(d.status)} tone={disputeTone(d.status)} />
					</span>
					<span class="text-sm tabular-nums text-muted">
						{reasonLabel(d.reason)} · {rupiah(d.requested_amount)}
					</span>
					{#if d.seller_awaiting}
						<span class="text-sm font-medium" data-testid="dispute-deadline">
							{remaining(d.seller_deadline_at)} untuk menanggapi
						</span>
					{/if}
				</a>
			</li>
		{/each}
	</ul>
{/if}

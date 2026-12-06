<script lang="ts">
	import type { DisputeEvidence } from '#lib/api/disputes.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import { messageOf } from '#lib/errors.ts';

	interface Props {
		items: DisputeEvidence[];
		fetchUrl: (mediaId: string) => Promise<string>;
	}
	let { items, fetchUrl }: Props = $props();
	const SIDE: Record<string, string> = { BUYER: 'Pembeli', SELLER: 'Penjual', ADMIN: 'Admin' };
	let urls = $state<Record<string, string>>({});
	let error = $state('');

	async function show(mediaId: string) {
		error = '';
		try {
			urls[mediaId] = await fetchUrl(mediaId);
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<ul class="grid grid-cols-2 gap-3" data-testid="evidence-gallery">
	{#each items as e (e.id)}
		<li
			class="flex flex-col gap-2 rounded-card bg-surface p-3 shadow-card"
			data-testid="evidence-item"
		>
			<span class="text-sm text-muted">Bukti {SIDE[e.side] ?? e.side}</span>
			{#if urls[e.media_id]}
				<img
					src={urls[e.media_id]}
					alt={`Bukti ${SIDE[e.side] ?? e.side}`}
					class="max-h-48 w-full rounded-button object-contain"
				/>
			{:else}
				<Button variant="secondary" onclick={() => show(e.media_id)} data-testid="evidence-show">
					Lihat bukti
				</Button>
			{/if}
		</li>
	{:else}
		<li class="text-sm text-muted" data-testid="evidence-empty">Belum ada bukti.</li>
	{/each}
</ul>
{#if error}<p role="alert" class="text-sm text-danger">{error}</p>{/if}

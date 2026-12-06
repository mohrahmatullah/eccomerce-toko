<script lang="ts">
	import { statusLabel } from './status.ts';

	interface Entry {
		from: string | null;
		to: string;
		actor: string;
		reason: string | null;
		at: string;
	}
	let { entries }: { entries: Entry[] } = $props();
	const fmt = (iso: string) =>
		new Date(iso).toLocaleString('id-ID', { dateStyle: 'short', timeStyle: 'short' });
</script>

<ol class="flex flex-col gap-2" data-testid="order-timeline">
	{#each entries as e, i (i)}
		<li class="flex items-start gap-3 text-sm">
			<span class="mt-1.5 size-2 shrink-0 rounded-chip bg-primary" aria-hidden="true"></span>
			<span>
				<span class="font-medium">{statusLabel(e.to)}</span>
				<span class="text-muted"> · {fmt(e.at)}{e.reason ? ` · ${e.reason}` : ''}</span>
			</span>
		</li>
	{/each}
</ol>

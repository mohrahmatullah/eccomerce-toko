<script lang="ts">
	interface Props {
		label: string;
		value: string;
		hint?: string;
		/** Titik + teks (bukan warna saja) untuk keadaan yang butuh perhatian. */
		alert?: string;
		testid: string;
	}
	let { label, value, hint, alert, testid }: Props = $props();
</script>

<div
	class="flex flex-col gap-1 rounded-card border border-border-admin bg-surface p-4"
	data-testid={testid}
>
	<p class="text-sm text-muted">{label}</p>
	<p class="text-2xl font-semibold tabular-nums" data-testid="{testid}-value">{value}</p>
	{#if hint}<p class="text-xs text-muted">{hint}</p>{/if}
	{#if alert}
		<p class="inline-flex items-center gap-2 text-sm text-danger" data-testid="{testid}-alert">
			<span class="size-2 rounded-chip bg-danger" aria-hidden="true"></span>{alert}
		</p>
	{/if}
</div>

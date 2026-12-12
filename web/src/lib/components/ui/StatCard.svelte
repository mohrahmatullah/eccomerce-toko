<script lang="ts">
	interface Props {
		label: string;
		value: string;
		hint?: string;
		/** Titik + teks (bukan warna saja) untuk keadaan yang butuh perhatian. */
		alert?: string;
		testid: string;
		/** Menimpa `data-testid` elemen nilai (default `${testid}-value`). */
		valueTestid?: string;
		/** `app` = bayangan lembut tanpa garis; `admin` = garis tipis tanpa bayangan. */
		variant?: 'app' | 'admin';
	}
	let { label, value, hint, alert, testid, valueTestid, variant = 'admin' }: Props = $props();
</script>

<div
	class="flex min-w-0 flex-col gap-1 rounded-card bg-surface p-4 {variant === 'admin'
		? 'border border-border-admin'
		: 'shadow-card'}"
	data-testid={testid}
>
	<p class="text-sm text-muted">{label}</p>
	<p class="text-2xl font-semibold tabular-nums" data-testid={valueTestid ?? `${testid}-value`}>
		{value}
	</p>
	{#if hint}<p class="text-xs text-muted">{hint}</p>{/if}
	{#if alert}
		<p class="inline-flex items-center gap-2 text-sm text-danger" data-testid="{testid}-alert">
			<span class="size-2 rounded-chip bg-danger" aria-hidden="true"></span>{alert}
		</p>
	{/if}
</div>

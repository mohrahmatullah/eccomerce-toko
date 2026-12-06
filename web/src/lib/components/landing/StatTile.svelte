<script lang="ts">
	let { label, value, testid }: { label: string; value: number; testid?: string } = $props();
	const fmt = (n: number) => new Intl.NumberFormat('id-ID').format(n);
</script>

<div class="rounded-card bg-surface p-4 text-center shadow-card" data-testid={testid}>
	<p class="text-2xl font-bold text-primary">{fmt(value)}</p>
	<p class="text-sm text-muted">{label}</p>
</div>

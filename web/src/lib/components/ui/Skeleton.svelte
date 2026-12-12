<script lang="ts">
	interface Props {
		lines?: number;
		/** `row` setinggi baris tabel, `card` setinggi kartu, `text` satu baris teks. */
		variant?: 'text' | 'card' | 'row';
		label?: string;
	}
	let { lines = 3, variant = 'text', label = 'Memuat…' }: Props = $props();

	const height = { text: 'h-4', card: 'h-24', row: 'h-row' };
	const items = $derived(Array.from({ length: lines }, (_, i) => i));
</script>

<div role="status" aria-busy="true" class="flex flex-col gap-3" data-testid="skeleton">
	<span class="sr-only">{label}</span>
	{#each items as i (i)}
		<div
			aria-hidden="true"
			class="w-full rounded-card bg-primary-tint motion-safe:animate-pulse {height[variant]}"
		></div>
	{/each}
</div>

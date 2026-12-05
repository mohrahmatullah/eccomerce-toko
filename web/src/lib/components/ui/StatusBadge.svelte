<script lang="ts">
	interface Props {
		label: string;
		tone: 'success' | 'warning' | 'danger' | 'info' | 'neutral';
		testid?: string;
	}
	let { label, tone, testid = 'status-badge' }: Props = $props();

	// Status = titik + teks (bukan warna saja).
	const dot = {
		success: 'bg-success',
		warning: 'bg-warning',
		danger: 'bg-danger',
		info: 'bg-info',
		neutral: 'bg-muted'
	};
</script>

<span class="inline-flex items-center gap-2 text-sm text-foreground" data-testid={testid}>
	<span class="size-2 rounded-chip {dot[tone]}" aria-hidden="true"></span>
	{label}
</span>

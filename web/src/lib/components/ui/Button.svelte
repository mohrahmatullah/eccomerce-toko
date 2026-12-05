<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		/** `cta` = satu aksi utama per layar (oranye). */
		variant?: 'primary' | 'cta' | 'secondary' | 'danger';
		loading?: boolean;
		children: Snippet;
	}
	let { variant = 'primary', loading = false, disabled, children, ...rest }: Props = $props();

	const styles = {
		primary: 'bg-primary text-primary-fg hover:bg-primary/90',
		cta: 'bg-accent text-accent-fg hover:bg-accent/90',
		secondary: 'border border-border bg-surface text-foreground hover:bg-primary-tint',
		danger: 'bg-danger text-primary-fg hover:bg-danger/90'
	};
</script>

<button
	class="inline-flex min-h-button min-w-touch cursor-pointer items-center justify-center rounded-button px-4 font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-50 {styles[
		variant
	]}"
	disabled={disabled || loading}
	aria-busy={loading}
	{...rest}
>
	{@render children()}
</button>

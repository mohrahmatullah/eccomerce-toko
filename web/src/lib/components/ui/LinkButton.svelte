<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAnchorAttributes } from 'svelte/elements';

	interface Props extends HTMLAnchorAttributes {
		href: string;
		/** `cta` = satu aksi utama per layar (oranye). */
		variant?: 'primary' | 'cta' | 'secondary' | 'danger';
		children: Snippet;
	}
	let { href, variant = 'primary', children, ...rest }: Props = $props();

	const styles = {
		primary: 'bg-primary text-primary-fg hover:bg-primary/90',
		cta: 'bg-accent text-accent-fg hover:bg-accent/90',
		secondary: 'border border-border bg-surface text-foreground hover:bg-primary-tint',
		danger: 'bg-danger text-primary-fg hover:bg-danger/90'
	};
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- href sudah dari resolve() pemanggil -->
<a
	{href}
	class="inline-flex min-h-button min-w-touch items-center justify-center rounded-button px-4 font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 {styles[
		variant
	]}"
	{...rest}
>
	{@render children()}
</a>

<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		label: string;
		onclose?: () => void;
		children: Snippet;
	}
	let { label, onclose, children }: Props = $props();
	let el: HTMLDialogElement | undefined = $state();

	export function show() {
		el?.showModal();
	}
	export function close() {
		el?.close();
	}
	// Klik pada latar (::backdrop) menjadikan <dialog> itu sendiri target klik.
	const backdrop = (e: MouseEvent) => e.target === e.currentTarget && close();
</script>

<!-- <dialog> bawaan: fokus terperangkap, Esc menutup, fokus kembali ke pemicu secara asli. -->
<dialog
	bind:this={el}
	aria-label={label}
	class="fixed inset-y-0 left-0 m-0 h-dvh max-h-none w-72 max-w-[85vw] overflow-y-auto overscroll-contain bg-sidebar p-0 text-sidebar-fg backdrop:bg-foreground/50"
	onclick={backdrop}
	onclose={() => onclose?.()}
>
	{@render children()}
</dialog>

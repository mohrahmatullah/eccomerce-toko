<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';

	interface Props {
		title: string;
		testid: string;
		onclose: () => void;
		children: Snippet;
	}
	let { title, testid, onclose, children }: Props = $props();

	// Bukan $state: penanda hanya untuk mencegah onclose terpanggil saat komponen dilepas.
	let alive = true;
	const modal: Attachment<HTMLDialogElement> = (el) => {
		alive = true;
		if (!el.open) el.showModal();
		return () => {
			alive = false;
			if (el.open) el.close();
		};
	};
	const backdrop = (e: MouseEvent) => e.target === e.currentTarget && onclose();
</script>

<!-- <dialog> bawaan: fokus masuk dan terperangkap, Esc menutup, fokus kembali ke pemicu secara asli. -->
<dialog
	{@attach modal}
	aria-labelledby="{testid}-title"
	data-testid={testid}
	class="m-auto flex w-full max-w-md flex-col gap-4 overscroll-contain rounded-card border border-border-admin bg-surface p-4 text-foreground backdrop:bg-foreground/40"
	onclick={backdrop}
	onclose={() => alive && onclose()}
>
	<h2 id="{testid}-title" class="text-lg font-semibold">{title}</h2>
	{@render children()}
</dialog>

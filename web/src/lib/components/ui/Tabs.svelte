<script lang="ts">
	interface Tab {
		value: string;
		label: string;
	}
	interface Props {
		label: string;
		tabs: Tab[];
		value: string;
		onchange?: (value: string) => void;
	}
	let { label, tabs, value = $bindable(), onchange }: Props = $props();

	function pick(v: string) {
		value = v;
		onchange?.(v);
	}
	// Panah kiri/kanan memindahkan pilihan (pola tablist WAI-ARIA, aktivasi otomatis).
	function key(e: KeyboardEvent, i: number) {
		const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
		if (!step) return;
		e.preventDefault();
		const next = tabs[(i + step + tabs.length) % tabs.length];
		pick(next.value);
		(e.currentTarget as HTMLElement).parentElement
			?.querySelector<HTMLElement>(`[data-tab="${next.value}"]`)
			?.focus();
	}
</script>

<div
	role="tablist"
	aria-label={label}
	class="flex gap-1 overflow-x-auto overscroll-x-contain [scrollbar-width:none]"
>
	{#each tabs as t, i (t.value)}
		<button
			type="button"
			role="tab"
			data-tab={t.value}
			aria-selected={value === t.value}
			tabindex={value === t.value ? 0 : -1}
			class="inline-flex min-h-touch shrink-0 items-center rounded-button px-4 text-sm font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {value ===
			t.value
				? 'bg-primary-soft font-semibold text-primary'
				: 'text-muted hover:bg-primary-tint hover:text-foreground'}"
			onclick={() => pick(t.value)}
			onkeydown={(e) => key(e, i)}
		>
			{t.label}
		</button>
	{/each}
</div>

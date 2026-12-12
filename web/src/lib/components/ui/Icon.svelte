<script lang="ts" module>
	export type IconName =
		| 'home'
		| 'list'
		| 'box'
		| 'store'
		| 'user'
		| 'flag'
		| 'alert'
		| 'bell'
		| 'menu'
		| 'chart'
		| 'filter'
		| 'lock'
		| 'search'
		| 'plus';

	// Ikon garis 24x24, satu tebal goresan (1,75); dekoratif, label ada pada teks atau aria-label induknya.
	const PATHS: Record<IconName, string> = {
		home: 'M3 11l9-8 9 8M5 10v10h14V10',
		list: 'M4 7h16M4 12h16M4 17h10',
		box: 'M21 8l-9-5-9 5v8l9 5 9-5V8zM3 8l9 5 9-5M12 13v8',
		store: 'M4 9l1.5-5h13L20 9M4 9v11h16V9M4 9h16M9 20v-6h6v6',
		user: 'M12 12a4 4 0 100-8 4 4 0 000 8zM4 21a8 8 0 0116 0',
		flag: 'M5 21V4M5 4h11l-2 4 2 4H5',
		alert: 'M12 3l10 18H2L12 3zM12 10v5M12 18v.5',
		bell: 'M6 16v-5a6 6 0 1112 0v5l2 2H4l2-2zM10 21h4',
		menu: 'M4 6h16M4 12h16M4 18h16',
		chart: 'M4 20V10M10 20V4M16 20v-8M22 20H2',
		filter: 'M3 5h18l-7 8v6l-4 2v-8L3 5z',
		lock: 'M6 11h12v10H6zM8 11V7a4 4 0 118 0v4',
		search: 'M11 19a8 8 0 100-16 8 8 0 000 16zM21 21l-4.3-4.3',
		plus: 'M12 5v14M5 12h14'
	};
</script>

<script lang="ts">
	let { name, class: cls = 'size-5' }: { name: IconName; class?: string } = $props();
</script>

<svg
	viewBox="0 0 24 24"
	class="shrink-0 fill-none stroke-current {cls}"
	stroke-width="1.75"
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"
>
	<path d={PATHS[name]} />
</svg>

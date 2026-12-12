<script lang="ts">
	interface Props {
		target?: string;
	}
	let { target = '#konten' }: Props = $props();
</script>

<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- tautan kait (anchor) dalam halaman -->
<a
	href={target}
	class="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:inline-flex focus:min-h-touch focus:items-center focus:rounded-button focus:bg-primary focus:px-4 focus:font-semibold focus:text-primary-fg focus:outline-none focus:ring-2 focus:ring-ring focus:ring-offset-2"
>
	Lewati ke konten
</a>

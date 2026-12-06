<script lang="ts">
	/** Logo DariDanKe (hijau di latar terang). `mark` = hanya ikon pin. */
	let { variant = 'full', class: cls = '' }: { variant?: 'full' | 'mark'; class?: string } =
		$props();
</script>

{#if variant === 'mark'}
	<img src="/icons/mark.svg" alt="DariDanKe" class="h-8 w-8 {cls}" width="32" height="32" />
{:else}
	<img src="/logo.svg" alt="DariDanKe" class="h-9 w-auto {cls}" width="150" height="36" />
{/if}

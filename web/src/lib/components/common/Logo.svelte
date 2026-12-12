<script lang="ts">
	/**
	 * Logo DariDanKe. `tone="light"` (default) = hijau di latar terang; `tone="dark"` = varian putih
	 * dengan pelat hijau tua sendiri, aman di latar gelap atau hijau (kontras terukur di logo.test.ts).
	 * `mark` = hanya ikon pin.
	 */
	let {
		variant = 'full',
		tone = 'light',
		class: cls = ''
	}: { variant?: 'full' | 'mark'; tone?: 'light' | 'dark'; class?: string } = $props();
</script>

{#if variant === 'mark'}
	<img src="/icons/mark.svg" alt="DariDanKe" class="h-8 w-8 {cls}" width="32" height="32" />
{:else}
	<img
		src={tone === 'dark' ? '/logo-white.svg' : '/logo.svg'}
		alt="DariDanKe"
		class="h-9 w-auto {cls}"
		width="150"
		height="36"
	/>
{/if}

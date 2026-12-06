<script lang="ts">
	let { items }: { items: { q: string; a: string }[] } = $props();
</script>

<div class="flex flex-col gap-2" data-testid="landing-faq">
	{#each items as it (it.q)}
		<details class="rounded-card bg-surface p-4 shadow-card">
			<summary
				class="cursor-pointer font-semibold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			>
				{it.q}
			</summary>
			<p class="mt-2 text-muted">{it.a}</p>
		</details>
	{/each}
</div>

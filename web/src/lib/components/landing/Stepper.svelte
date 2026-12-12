<script lang="ts">
	let { steps }: { steps: { title: string; text: string }[] } = $props();
</script>

<ol class="flex flex-col gap-3" data-testid="landing-steps">
	{#each steps as s, i (s.title)}
		<li class="flex gap-3 rounded-card bg-surface p-4 shadow-card">
			<span
				class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-primary font-bold text-primary-fg"
				aria-hidden="true"
			>
				{i + 1}
			</span>
			<span><strong class="block">{s.title}</strong><span class="text-muted">{s.text}</span></span>
		</li>
	{/each}
</ol>

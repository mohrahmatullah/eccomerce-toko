<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		caption: string;
		head: Snippet;
		children: Snippet;
		testid?: string;
	}
	let { caption, head, children, testid }: Props = $props();
</script>

<!-- Gaya admin: garis tipis (hairline), header sticky, baris 52 px. Gulir mendatar di layar sempit. -->
<div
	class="overflow-x-auto rounded-card border border-border-admin bg-surface"
	data-testid={testid}
>
	<table class="w-full min-w-[48rem] border-collapse text-left text-sm">
		<caption class="sr-only">{caption}</caption>
		<thead class="sticky top-0 bg-surface-admin text-muted">
			<tr class="h-10 border-b border-border-admin">{@render head()}</tr>
		</thead>
		<tbody class="[&>tr]:h-[3.25rem] [&>tr]:border-b [&>tr]:border-border-admin">
			{@render children()}
		</tbody>
	</table>
</div>

<script lang="ts">
	interface Props {
		message: string;
		testid?: string;
	}
	let { message, testid = 'error-banner' }: Props = $props();
</script>

<div
	role="alert"
	data-testid={testid}
	class="rounded-button bg-danger-soft px-3 py-2 text-sm text-danger"
>
	{message}
</div>

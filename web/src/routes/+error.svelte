<script lang="ts">
	import { page } from '$app/state';
</script>

<main class="mx-auto flex min-h-screen max-w-md flex-col justify-center gap-4 p-4">
	<h1 class="text-2xl font-semibold">
		{page.status === 403 ? 'Akses ditolak' : 'Terjadi kesalahan'}
	</h1>
	<p
		role="alert"
		data-testid="error-message"
		class="rounded-button bg-danger-soft px-3 py-2 text-danger"
	>
		{page.error?.message}
	</p>
</main>

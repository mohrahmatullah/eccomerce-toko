<script lang="ts">
	import type { Snippet } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { logout } from '#lib/api/admin.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import { activeItem, navFor } from '#lib/nav.ts';

	let {
		data,
		children
	}: { data: { role: string | null; name: string | null }; children: Snippet } = $props();

	const items = $derived(navFor(data.role));
	const current = $derived(activeItem(page.url.pathname));
	const groups = $derived([
		{ id: 'utama', label: '', items: items.filter((i) => i.group === 'utama') },
		{ id: 'pengaturan', label: 'PENGATURAN', items: items.filter((i) => i.group === 'pengaturan') }
	]);

	const roleLabel: Record<string, string> = {
		SUPER_ADMIN: 'Super admin',
		OPS_ADMIN: 'Ops admin',
		DISPUTE_MEDIATOR: 'Mediator sengketa',
		SUPPORT_VIEWER: 'Support (baca saja)'
	};

	async function signOut() {
		await logout();
		await goto(resolve('/(admin)/admin/login'));
	}
</script>

<div class="flex min-h-screen flex-col bg-surface-admin md:flex-row">
	<nav
		aria-label="Menu admin"
		class="flex w-full shrink-0 flex-row gap-1 overflow-x-auto bg-sidebar p-2 text-sidebar-fg md:min-h-screen md:w-sidebar md:flex-col md:overflow-visible md:p-3"
	>
		<p class="hidden px-3 py-2 text-lg font-semibold text-primary-fg md:block">
			DariDanKe <span class="font-medium text-sidebar-muted">Admin</span>
		</p>
		{#each groups as g (g.id)}
			{#if g.items.length}
				{#if g.label}
					<p class="hidden px-3 pt-4 text-xs font-semibold text-sidebar-muted md:block">
						{g.label}
					</p>
				{/if}
				<!-- eslint-disable svelte/no-navigation-without-resolve -- href dari registri nav, bukan rute bertipe -->
				{#each g.items as i (i.id)}
					<a
						href={i.href}
						data-testid="nav-{i.id}"
						aria-current={current?.id === i.id ? 'page' : undefined}
						class="whitespace-nowrap rounded-button px-3 py-2 text-sm hover:bg-sidebar-active/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {current?.id ===
						i.id
							? 'bg-sidebar-active font-semibold text-primary-fg'
							: ''}"
					>
						{i.label}
					</a>
				{/each}
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{/if}
		{/each}
	</nav>
	<div class="flex min-w-0 flex-1 flex-col">
		<header
			class="flex items-center justify-between border-b border-border-admin bg-surface px-4 py-3 md:px-6"
		>
			<p class="text-sm text-muted" data-testid="breadcrumb">
				Admin / <b class="text-foreground">{current?.label ?? ''}</b>
			</p>
			<div class="flex items-center gap-3">
				<span class="text-sm" data-testid="admin-user">
					{data.name ?? ''}
					<small class="text-muted">{roleLabel[data.role ?? ''] ?? ''}</small>
				</span>
				<Button variant="secondary" onclick={signOut} data-testid="admin-logout">Keluar</Button>
			</div>
		</header>
		<main class="flex flex-col gap-4 p-4 md:p-6">
			{@render children()}
		</main>
	</div>
</div>

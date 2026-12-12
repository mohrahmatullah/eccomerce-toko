<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import Icon, { type IconName } from '#lib/components/ui/Icon.svelte';
	import { activeItem, navFor } from '#lib/nav.ts';
	import Drawer from './Drawer.svelte';
	import SkipLink from './SkipLink.svelte';

	interface Props {
		role: string | null;
		name: string | null;
		pathname: string;
		onsignout: () => void | Promise<void>;
		children: Snippet;
	}
	let { role, name, pathname, onsignout, children }: Props = $props();

	const RAIL_KEY = 'ddk_admin_rail';
	const ICONS: Record<string, IconName> = {
		dashboard: 'chart',
		orders: 'list',
		stores: 'store',
		buyers: 'user',
		disputes: 'flag',
		'fraud-flags': 'alert',
		reviews: 'flag',
		notifications: 'bell',
		'wa-templates': 'list',
		categories: 'box',
		announcements: 'bell',
		reports: 'chart',
		settings: 'lock',
		admins: 'user',
		audit: 'search'
	};
	const ROLE_LABEL: Record<string, string> = {
		SUPER_ADMIN: 'Super admin',
		OPS_ADMIN: 'Ops admin',
		DISPUTE_MEDIATOR: 'Mediator sengketa',
		SUPPORT_VIEWER: 'Support (baca saja)'
	};

	const items = $derived(navFor(role));
	const current = $derived(activeItem(pathname));
	const groups = $derived([
		{ id: 'utama', label: '', items: items.filter((i) => i.group === 'utama') },
		{ id: 'pengaturan', label: 'PENGATURAN', items: items.filter((i) => i.group === 'pengaturan') }
	]);

	let rail = $state(false);
	let drawer: Drawer | undefined = $state();

	onMount(() => {
		try {
			rail = localStorage.getItem(RAIL_KEY) === '1';
		} catch {
			// penyimpanan diblokir: mulai dalam keadaan terbuka
		}
	});
	function toggleRail() {
		rail = !rail;
		try {
			localStorage.setItem(RAIL_KEY, rail ? '1' : '0');
		} catch {
			// tidak dapat menyimpan; pilihan hanya berlaku di sesi ini
		}
	}

	const link =
		'flex min-h-touch items-center gap-3 rounded-button px-3 text-sm hover:bg-sidebar-active/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const activeCls = 'bg-sidebar-active font-semibold text-primary-fg';
</script>

{#snippet navList(prefix: string, collapsed: boolean, onpick?: () => void)}
	<!-- eslint-disable svelte/no-navigation-without-resolve -- href dari registri nav, bukan rute bertipe -->
	{#each groups as g (g.id)}
		{#if g.items.length}
			{#if g.label && !collapsed}
				<p class="px-3 pt-4 text-xs font-semibold text-sidebar-muted">{g.label}</p>
			{:else if g.label}
				<hr class="my-2 border-sidebar-muted/30" />
			{/if}
			{#each g.items as i (i.id)}
				<a
					href={i.href}
					data-testid="{prefix}-{i.id}"
					aria-label={collapsed ? i.label : undefined}
					title={collapsed ? i.label : undefined}
					aria-current={current?.id === i.id ? 'page' : undefined}
					class="{link} {collapsed ? 'justify-center' : ''} {current?.id === i.id ? activeCls : ''}"
					onclick={onpick}
				>
					<Icon name={ICONS[i.id] ?? 'list'} />
					{#if !collapsed}{i.label}{/if}
				</a>
			{/each}
		{/if}
	{/each}
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
{/snippet}

<SkipLink />
<div class="flex min-h-dvh bg-surface-admin">
	<nav
		aria-label="Menu admin"
		data-testid="admin-sidebar"
		class="sticky top-0 hidden h-dvh shrink-0 flex-col gap-1 overflow-y-auto bg-sidebar p-3 text-sidebar-fg lg:flex {rail
			? 'w-rail'
			: 'w-sidebar'}"
	>
		<p class="px-3 py-2 text-lg font-semibold text-primary-fg">
			{#if rail}DDK{:else}DariDanKe <span class="font-medium text-sidebar-muted">Admin</span>{/if}
		</p>
		{@render navList('nav', rail)}
		<button
			type="button"
			class="{link} mt-auto text-sidebar-fg {rail ? 'justify-center' : ''}"
			aria-expanded={!rail}
			aria-label={rail ? 'Perluas menu' : 'Ciutkan menu'}
			onclick={toggleRail}
			data-testid="admin-rail-toggle"
		>
			<Icon name="menu" />
			{#if !rail}Ciutkan{/if}
		</button>
	</nav>

	<Drawer bind:this={drawer} label="Menu admin">
		<nav aria-label="Menu admin (ponsel)" class="flex flex-col gap-1 p-3">
			<p class="px-3 py-2 text-lg font-semibold text-primary-fg">
				DariDanKe <span class="font-medium text-sidebar-muted">Admin</span>
			</p>
			{@render navList('dnav', false, () => drawer?.close())}
		</nav>
	</Drawer>

	<div class="flex min-w-0 flex-1 flex-col">
		<header
			class="flex items-center justify-between gap-3 border-b border-border-admin bg-surface px-4 py-2 md:px-6"
		>
			<div class="flex min-w-0 items-center gap-2">
				<button
					type="button"
					class="inline-flex min-h-touch min-w-touch items-center justify-center rounded-button hover:bg-surface-admin focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring lg:hidden"
					aria-label="Buka menu"
					onclick={() => drawer?.show()}
					data-testid="admin-menu"
				>
					<Icon name="menu" />
				</button>
				<p class="truncate text-sm text-muted" data-testid="breadcrumb">
					Admin / <b class="text-foreground">{current?.label ?? ''}</b>
				</p>
			</div>
			<div class="flex shrink-0 items-center gap-3">
				<span class="hidden text-sm sm:inline" data-testid="admin-user">
					{name ?? ''}
					<small class="text-muted">{ROLE_LABEL[role ?? ''] ?? ''}</small>
				</span>
				<button
					type="button"
					class="inline-flex min-h-button items-center rounded-button border border-border bg-surface px-4 text-sm font-semibold hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
					onclick={onsignout}
					data-testid="admin-logout"
				>
					Keluar
				</button>
			</div>
		</header>
		<main
			id="konten"
			tabindex="-1"
			class="mx-auto flex w-full max-w-screen-2xl flex-col gap-4 p-4 focus:outline-none md:p-6"
		>
			{@render children()}
		</main>
	</div>
</div>

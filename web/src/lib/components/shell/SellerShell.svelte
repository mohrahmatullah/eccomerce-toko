<script lang="ts">
	import type { Snippet } from 'svelte';
	import Logo from '#lib/components/common/Logo.svelte';
	import Icon from '#lib/components/ui/Icon.svelte';
	import { SELLER_NAV, SELLER_TABS, activeSellerItem, activeSellerTab } from '#lib/nav-seller.ts';
	import SkipLink from './SkipLink.svelte';

	let { pathname, children }: { pathname: string; children: Snippet } = $props();

	const activeItem = $derived(activeSellerItem(pathname)?.id);
	const activeTab = $derived(activeSellerTab(pathname));
	const link =
		'flex min-h-touch items-center rounded-button text-sm font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
</script>

<SkipLink />
<div class="flex min-h-dvh bg-background">
	<!-- eslint-disable svelte/no-navigation-without-resolve -- href dari registri nav, bukan rute bertipe -->
	<nav
		aria-label="Menu penjual"
		data-testid="seller-sidebar"
		class="sticky top-0 hidden h-dvh w-52 shrink-0 flex-col gap-1 overflow-y-auto bg-surface p-3 shadow-card md:flex xl:w-60"
	>
		<div class="px-2 pb-4 pt-1"><Logo /></div>
		{#each SELLER_NAV as i (i.id)}
			<a
				href={i.href}
				data-testid="snav-{i.id}"
				aria-current={activeItem === i.id ? 'page' : undefined}
				class="{link} gap-3 px-3 hover:bg-primary-tint {activeItem === i.id
					? 'bg-primary-tint font-semibold text-primary'
					: 'text-foreground'}"
			>
				<Icon name={i.icon} />{i.label}
			</a>
		{/each}
	</nav>

	<div class="flex min-w-0 flex-1 flex-col">
		<header class="flex min-h-14 items-center gap-2 bg-surface px-4 shadow-card">
			<div class="flex min-w-0 flex-1 items-center gap-2 md:hidden"><Logo variant="mark" /></div>
			<p class="hidden min-w-0 flex-1 text-sm text-muted md:block">Penjual</p>
			<a
				href="/seller/notifications"
				data-testid="seller-bell"
				aria-label="Notifikasi"
				class="inline-flex min-h-touch min-w-touch items-center justify-center rounded-button text-foreground hover:bg-primary-tint focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			>
				<Icon name="bell" />
			</a>
		</header>

		<main
			id="konten"
			tabindex="-1"
			class="mx-auto flex w-full max-w-screen-2xl flex-1 flex-col gap-4 p-4 pb-24 focus:outline-none md:p-6 md:pb-6"
		>
			{@render children()}
		</main>

		<nav
			aria-label="Menu utama"
			data-testid="seller-tabbar"
			class="fixed inset-x-0 bottom-0 z-10 grid grid-cols-5 bg-surface pb-[env(safe-area-inset-bottom)] shadow-[0_-1px_0_var(--color-border)] md:hidden"
		>
			{#each SELLER_TABS as t (t.id)}
				<a
					href={t.href}
					data-testid="tab-{t.id}"
					aria-current={activeTab === t.id ? 'page' : undefined}
					class="flex min-h-touch flex-col items-center justify-center gap-0.5 py-1.5 text-xs font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring {activeTab ===
					t.id
						? 'font-semibold text-primary'
						: 'text-muted'}"
				>
					<span
						class="grid h-7 w-14 place-items-center rounded-chip {activeTab === t.id
							? 'bg-primary-soft'
							: ''}"
					>
						<Icon name={t.icon} />
					</span>
					{t.label}
				</a>
			{/each}
		</nav>
	</div>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
</div>

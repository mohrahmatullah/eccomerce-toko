<script lang="ts">
	import StatusBadge from '../ui/StatusBadge.svelte';
	import { rupiah, statusLabel, statusTone } from './status.ts';

	interface Props {
		order: {
			short_code: string;
			order_code: string;
			status: string;
			total_amount: number;
			items_count: number;
		};
		href: string;
	}
	let { order, href }: Props = $props();
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- href sudah dari resolve() pemanggil -->
<a
	{href}
	class="flex items-center justify-between gap-4 rounded-card bg-surface p-4 shadow-card focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
	data-testid="order-card"
>
	<span class="flex min-w-0 flex-col">
		<span class="font-semibold">{order.order_code}</span>
		<span class="text-sm tabular-nums text-muted">
			{order.items_count} item · {rupiah(order.total_amount)}
		</span>
	</span>
	<StatusBadge label={statusLabel(order.status)} tone={statusTone(order.status)} />
</a>

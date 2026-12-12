import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import Timeline from './Timeline.svelte';
import PinInput from './PinInput.svelte';
import OrderCard from './OrderCard.svelte';
import { statusLabel, statusTone } from './status.ts';

describe('komponen pesanan', () => {
	it('status: label dan nada', () => {
		expect(statusLabel('OUT_FOR_DELIVERY')).toBe('Diantar');
		expect(statusTone('COMPLETED')).toBe('success');
		expect(statusTone('EXPIRED')).toBe('danger');
	});
	it('Timeline menampilkan setiap langkah', () => {
		render(Timeline, {
			entries: [
				{
					from: null,
					to: 'PENDING_SELLER',
					actor: 'BUYER',
					reason: null,
					at: '2026-12-06T01:00:00Z'
				},
				{
					from: 'PENDING_SELLER',
					to: 'ACCEPTED',
					actor: 'SELLER',
					reason: null,
					at: '2026-12-06T01:05:00Z'
				}
			]
		});
		expect(screen.getByTestId('order-timeline').querySelectorAll('li')).toHaveLength(2);
		expect(screen.getByText('Diterima')).toBeTruthy();
	});
	it('PinInput: hanya 6 digit yang boleh dikirim', async () => {
		const onsubmit = vi.fn();
		render(PinInput, { onsubmit });
		const input = screen.getByTestId('pin-input') as HTMLInputElement;
		const btn = screen.getByTestId('pin-submit') as HTMLButtonElement;
		await fireEvent.input(input, { target: { value: '12ab' } });
		expect(btn.disabled).toBe(true);
		await fireEvent.input(input, { target: { value: '123456' } });
		expect(btn.disabled).toBe(false);
		await fireEvent.click(btn);
		expect(onsubmit).toHaveBeenCalledWith('123456');
	});
	it('OrderCard menampilkan kode, total, status', () => {
		render(OrderCard, {
			order: {
				short_code: 'ab',
				order_code: 'DDK-1',
				status: 'PENDING_SELLER',
				total_amount: 25000,
				items_count: 2
			},
			href: '/seller/orders/x'
		});
		expect(screen.getByText('DDK-1')).toBeTruthy();
		expect(screen.getByText('Menunggu penjual')).toBeTruthy();
	});
});

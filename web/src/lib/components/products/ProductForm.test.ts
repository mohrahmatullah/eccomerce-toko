import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	publicCategories: vi.fn().mockResolvedValue([{ id: 'c1', name: 'Sayur', children: [] }])
}));
import ProductForm from './ProductForm.svelte';

const save = vi.fn();
beforeEach(() => save.mockReset());

describe('ProductForm', () => {
	it('galat di bawah kolom, fokus ke kolom salah pertama, tanpa permintaan', async () => {
		render(ProductForm, { save });
		await fireEvent.input(screen.getByTestId('prd-name'), { target: { value: 'Tomat segar' } });
		await fireEvent.click(screen.getByTestId('prd-save'));
		const price = screen.getByTestId('prd-price');
		expect(price.getAttribute('aria-invalid')).toBe('true');
		expect(document.getElementById('prd-price-error')?.textContent).toContain('Harga');
		await vi.waitFor(() => expect(document.activeElement).toBe(price));
		expect(save).not.toHaveBeenCalled();
	});
	it('nama kosong: fokus ke Nama produk (urutan visual)', async () => {
		render(ProductForm, { save });
		await fireEvent.click(screen.getByTestId('prd-save'));
		await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByTestId('prd-name')));
	});
	it('bilah simpan lengket dan bagian berkartu', () => {
		render(ProductForm, { save });
		expect(
			screen.getByTestId('prd-save').closest('[data-testid="prd-savebar"]')!.className
		).toContain('sticky');
		expect(screen.getAllByRole('group').length).toBeGreaterThanOrEqual(3);
	});
});

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listProducts: vi.fn(),
	setStock: vi.fn(),
	setProductsStatus: vi.fn(),
	deleteProduct: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import { ApiError } from '#lib/api/client.ts';
import Page from './+page.svelte';

const p = (id: string, name: string, over = {}) => ({
	id,
	name,
	description: null,
	category_id: 'c',
	price: 12000,
	unit: 'kg',
	qty_step: 1,
	min_qty: 1,
	max_qty_per_order: null,
	track_stock: true,
	stock: 5,
	sold_out: false,
	status: 'ACTIVE',
	moderation_flag: false,
	images: [],
	...over
});
beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.listProducts).mockResolvedValue({
		rows: [p('a', 'Bayam'), p('b', 'Cabai', { sold_out: true, stock: 0 })],
		nextCursor: null
	} as never);
});

describe('daftar produk penjual', () => {
	it('kartu grid 1/2/3 kolom; status titik + teks; harga tabular', async () => {
		render(Page);
		const items = await screen.findAllByTestId('prd-item');
		expect(items).toHaveLength(2);
		expect(items[0].parentElement!.className).toContain('md:grid-cols-2');
		expect(items[0].parentElement!.className).toContain('xl:grid-cols-3');
		expect(screen.getAllByTestId('status-badge')[1].textContent).toContain('Habis');
		expect(screen.getAllByTestId('prd-price-cell')[0].className).toContain('tabular-nums');
	});
	it('Tambah produk adalah satu-satunya aksi oranye', async () => {
		render(Page);
		await screen.findAllByTestId('prd-item');
		expect(screen.getByTestId('prd-add').className).toContain('bg-accent');
		const orange = document.querySelectorAll('.bg-accent');
		expect(orange).toHaveLength(1);
	});
	it('memuat: kerangka; kosong: keadaan kosong dengan aksi', async () => {
		vi.mocked(api.listProducts).mockResolvedValue({ rows: [], nextCursor: null } as never);
		render(Page);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
		expect(await screen.findByTestId('prd-empty')).toBeTruthy();
	});
	it('galat: pesan server, data lama tetap, Coba lagi', async () => {
		render(Page);
		await screen.findAllByTestId('prd-item');
		vi.mocked(api.listProducts).mockRejectedValueOnce(
			new ApiError(503, 'X', 'Server sibuk (503).')
		);
		await fireEvent.submit(screen.getByTestId('prd-search').closest('form')!);
		expect((await screen.findByRole('alert')).textContent).toContain('Server sibuk (503).');
		expect(screen.getAllByTestId('prd-item')).toHaveLength(2);
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		await vi.waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
	});
	it('simpan stok inline memanggil setStock', async () => {
		vi.mocked(api.setStock).mockResolvedValue(undefined as never);
		render(Page);
		const first = (await screen.findAllByTestId('prd-item'))[0];
		await fireEvent.click(first.querySelector('[data-testid="prd-stock-save"]')!);
		expect(api.setStock).toHaveBeenCalledWith('a', 5);
	});
});

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { ApiError } from '#lib/api/client.ts';
import type { WaTemplate } from '#lib/api/admin.ts';

vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	listWaTemplates: vi.fn(),
	saveWaTemplate: vi.fn(),
	testWaTemplate: vi.fn()
}));

import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const tpl: WaTemplate = {
	name: 'order_new',
	language: 'id',
	category: 'UTILITY',
	body_preview: 'Halo {{1}}, pesanan {{2}} masuk.',
	variables: [
		{ name: 'nama', example: 'Budi' },
		{ name: 'kode', example: 'DDK-0001' }
	],
	meta_status: 'APPROVED',
	is_active: true,
	updated_at: '2026-12-05T03:00:00Z'
};

beforeEach(() => {
	localStorage.clear();
	localStorage.setItem('ddk_admin_role', 'OPS_ADMIN');
	vi.resetAllMocks();
	vi.mocked(api.listWaTemplates).mockResolvedValue([tpl]);
});

describe('renderPreview', () => {
	it('mengganti {{i}} dengan contoh variabel ke-i dan membiarkan yang di luar jumlah', () => {
		expect(api.renderPreview(tpl.body_preview, tpl.variables)).toBe(
			'Halo Budi, pesanan DDK-0001 masuk.'
		);
		expect(api.renderPreview('x {{3}}', tpl.variables)).toBe('x {{3}}');
	});
});

describe('/admin/wa-templates', () => {
	it.each(['SUPPORT_VIEWER', 'DISPUTE_MEDIATOR'])(
		'peran %s ditolak tanpa memanggil API',
		async (role) => {
			localStorage.setItem('ddk_admin_role', role);
			render(Page);
			expect(await screen.findByText('Anda tidak berhak mengakses halaman ini.')).toBeTruthy();
			expect(api.listWaTemplates).not.toHaveBeenCalled();
		}
	);

	it('penolakan 403 dari server ditampilkan sebagai penolakan halaman', async () => {
		localStorage.clear();
		vi.mocked(api.listWaTemplates).mockRejectedValue(
			new ApiError(403, 'FORBIDDEN_ROLE', 'Anda tidak berhak mengakses halaman ini.')
		);
		render(Page);
		expect(await screen.findByText('Anda tidak berhak mengakses halaman ini.')).toBeTruthy();
	});

	it('daftar template dengan pratinjau terender', async () => {
		render(Page);
		expect(await screen.findByText('order_new')).toBeTruthy();
		expect(screen.getByTestId('tpl-preview-order_new').textContent).toBe(
			'Halo Budi, pesanan DDK-0001 masuk.'
		);
	});

	it('menyimpan perubahan lewat PUT dengan variabel sesuai', async () => {
		vi.mocked(api.saveWaTemplate).mockResolvedValue({ ...tpl, body_preview: 'Hai {{1}}' });
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Ubah order_new' }));
		await fireEvent.input(screen.getByLabelText('Isi pesan'), { target: { value: 'Hai {{1}}' } });
		expect(screen.getByTestId('editor-preview').textContent).toBe('Hai Budi');
		await fireEvent.click(screen.getByRole('button', { name: 'Simpan' }));
		await waitFor(() =>
			expect(api.saveWaTemplate).toHaveBeenCalledWith('order_new', {
				body_preview: 'Hai {{1}}',
				variables: tpl.variables,
				category: 'UTILITY',
				language: 'id',
				is_active: true
			})
		);
	});

	it('menampilkan galat validasi dari server dan tidak menutup editor', async () => {
		vi.mocked(api.saveWaTemplate).mockRejectedValue(
			new ApiError(400, 'VALIDATION_ERROR', 'Variabel template tidak sesuai.')
		);
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Ubah order_new' }));
		await fireEvent.input(screen.getByLabelText('Isi pesan'), { target: { value: 'x {{9}}' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Simpan' }));
		const alert = await screen.findByRole('alert');
		expect(alert.textContent).toContain('Variabel template tidak sesuai.');
		expect(screen.getByLabelText('Isi pesan')).toBeTruthy();
	});

	it('Uji kirim menampilkan pesan hasil', async () => {
		vi.mocked(api.testWaTemplate).mockResolvedValue({
			status: 'SENT',
			message: 'Terkirim ke nomor admin'
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Uji kirim order_new' }));
		expect(await screen.findByText('Terkirim ke nomor admin')).toBeTruthy();
		expect(api.testWaTemplate).toHaveBeenCalledWith('order_new');
	});
});

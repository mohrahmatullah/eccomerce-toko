import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getDraft: vi.fn(),
	saveDraft: vi.fn(),
	submitOnboarding: vi.fn(),
	uploadMedia: vi.fn()
}));

import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.getDraft).mockResolvedValue(null);
	vi.mocked(api.saveDraft).mockResolvedValue({});
});

const type = (id: string, v: string) =>
	fireEvent.input(document.getElementById(id)!, { target: { value: v } });

describe('wizard pendaftaran toko', () => {
	it('nama terlalu pendek ditahan di klien dan draft tidak disimpan', async () => {
		render(Page);
		await type('reg-name', 'ab');
		await type('reg-address', 'Jl. Mawar 5');
		await fireEvent.click(screen.getByTestId('reg-next'));
		expect(await screen.findByText('Nama toko 3 sampai 60 karakter.')).toBeTruthy();
		expect(api.saveDraft).not.toHaveBeenCalled();
	});

	it('langkah 1 valid menyimpan draft dan maju ke langkah 2', async () => {
		render(Page);
		await type('reg-name', 'Warung Bu Sri');
		await type('reg-address', 'Jl. Mawar 5');
		await fireEvent.click(screen.getByTestId('reg-next'));
		await waitFor(() => expect(api.saveDraft).toHaveBeenCalled());
		expect(await screen.findByText(/Langkah 2 dari 4/)).toBeTruthy();
	});

	it('draft tidak pernah memuat NIK', async () => {
		render(Page);
		await type('reg-name', 'Warung Bu Sri');
		await type('reg-address', 'Jl. Mawar 5');
		await fireEvent.click(screen.getByTestId('reg-next'));
		await waitFor(() => expect(api.saveDraft).toHaveBeenCalled());
		const saved = JSON.stringify(vi.mocked(api.saveDraft).mock.calls[0][0]);
		expect(saved).not.toMatch(/nik/i);
	});

	it('melanjutkan dari draft tersimpan', async () => {
		vi.mocked(api.getDraft).mockResolvedValue({
			step: 2,
			data: { name: 'Warung Lama', address_text: 'Jl. X' }
		});
		render(Page);
		expect(await screen.findByText(/Langkah 2 dari 4/)).toBeTruthy();
	});
});

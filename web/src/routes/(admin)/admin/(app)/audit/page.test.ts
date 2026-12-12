import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('#lib/api/console.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/console.ts')>()),
	listAudit: vi.fn(),
	downloadCsv: vi.fn()
}));
import * as api from '#lib/api/console.ts';
import Page from './+page.svelte';

const row = {
	id: 1,
	created_at: '2026-12-01T00:00:00Z',
	admin_email: 'sa@uji.test',
	action: 'USER_SUSPEND',
	target_type: 'USER',
	target_id: 'u1',
	reason: 'Penipuan',
	ip: null
};

beforeEach(() => vi.resetAllMocks());

describe('audit log', () => {
	it('hanya baca: tidak ada tombol ubah/hapus; filter dan ekspor memakai filter yang sama', async () => {
		vi.mocked(api.listAudit).mockResolvedValue({ rows: [row], next: null });
		vi.mocked(api.downloadCsv).mockResolvedValue();
		render(Page);
		expect(await screen.findByTestId('audit-row')).toBeTruthy();
		expect(screen.queryByRole('button', { name: /ubah|hapus|edit|delete/i })).toBeNull();
		await fireEvent.input(screen.getByLabelText('Filter aksi (mis. USER_SUSPEND)'), {
			target: { value: 'USER_SUSPEND' }
		});
		await fireEvent.click(screen.getByTestId('audit-filter'));
		await fireEvent.click(screen.getByTestId('audit-export'));
		expect(api.listAudit).toHaveBeenLastCalledWith({ action: 'USER_SUSPEND', cursor: undefined });
		expect(vi.mocked(api.downloadCsv).mock.calls[0][0]).toBe(
			'/admin/audit-logs?action=USER_SUSPEND&format=csv'
		);
	});
});

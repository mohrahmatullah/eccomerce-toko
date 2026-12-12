import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/state', () => ({ page: { params: { id: 'd1' } } }));
vi.mock('#lib/api/admin.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/admin.ts')>()),
	getAdminDispute: vi.fn(),
	decideDispute: vi.fn(),
	requestEvidence: vi.fn(),
	forceRefund: vi.fn(),
	markRefundDefaulted: vi.fn(),
	reauthAdmin: vi.fn(),
	adminEvidenceUrl: vi.fn()
}));
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/admin.ts';
import Page from './+page.svelte';

const base = {
	id: 'd1',
	order_id: 'o1',
	order_code: 'DDK-1',
	reason: 'NOT_RECEIVED',
	description: 'Barang tidak pernah sampai',
	requested_amount: 30000,
	total_amount: 30000,
	status: 'SELLER_RESPONDED',
	sla_overdue: false,
	decision: null,
	decision_amount: null,
	decision_note: null,
	return_required: false,
	return_status: 'NONE',
	store: { id: 's', name: 'Warung' },
	refund: null,
	evidence: [],
	messages: [],
	timeline: [],
	handover: {
		verified_at: '2026-12-06T08:00:00Z',
		seller_distance_m: 42,
		seller_gps: { lat: -6.2, lng: 106.8 },
		attempts: 1,
		lockout_flagged_at: null,
		override_reason: null
	},
	delivery_failure: null
} as unknown as import('#lib/api/admin.ts').AdminDisputeDetail;

beforeEach(() => {
	localStorage.clear();
	vi.resetAllMocks();
	vi.mocked(api.getAdminDispute).mockResolvedValue(base);
	vi.mocked(api.decideDispute).mockResolvedValue();
});

describe('detail sengketa admin', () => {
	it('menampilkan log PIN dan GPS untuk klaim tidak diterima', async () => {
		localStorage.setItem('ddk_admin_role', 'DISPUTE_MEDIATOR');
		render(Page);
		const log = await screen.findByTestId('handover-log');
		expect(log.textContent).toContain('jarak penjual 42 m');
		expect(log.textContent).toContain('-6.20000, 106.80000');
	});
	it('mediator melihat form keputusan; catatan kosong ditolak tanpa request', async () => {
		localStorage.setItem('ddk_admin_role', 'DISPUTE_MEDIATOR');
		render(Page);
		await fireEvent.click(await screen.findByTestId('decision-submit'));
		expect(screen.getByText('Catatan keputusan wajib diisi.')).toBeTruthy();
		expect(api.decideDispute).not.toHaveBeenCalled();
	});
	it('refund sebagian mengirim nominal dan catatan', async () => {
		localStorage.setItem('ddk_admin_role', 'SUPER_ADMIN');
		render(Page);
		await screen.findByTestId('decision-form');
		await fireEvent.change(screen.getByLabelText('Keputusan'), {
			target: { value: 'REFUND_PARTIAL' }
		});
		await fireEvent.input(await screen.findByLabelText('Nominal refund (Rp)'), {
			target: { value: '9000' }
		});
		await fireEvent.input(screen.getByTestId('decision-note'), {
			target: { value: 'Sebagian rusak' }
		});
		await fireEvent.click(screen.getByTestId('decision-submit'));
		expect(api.decideDispute).toHaveBeenCalledWith('d1', {
			decision: 'REFUND_PARTIAL',
			note: 'Sebagian rusak',
			amount: 9000
		});
	});
	it('OPS_ADMIN dan SUPPORT_VIEWER tidak melihat tombol keputusan', async () => {
		for (const r of ['OPS_ADMIN', 'SUPPORT_VIEWER']) {
			localStorage.setItem('ddk_admin_role', r);
			const { unmount } = render(Page);
			await screen.findByTestId('admin-dispute-detail');
			expect(screen.queryByTestId('decision-submit')).toBeNull();
			unmount();
		}
	});
	it('401 pada keputusan meminta konfirmasi kata sandi', async () => {
		localStorage.setItem('ddk_admin_role', 'DISPUTE_MEDIATOR');
		vi.mocked(api.decideDispute).mockRejectedValue(new ApiError(401, 'UNAUTHENTICATED', 'x'));
		render(Page);
		await fireEvent.input(await screen.findByTestId('decision-note'), { target: { value: 'ok' } });
		await fireEvent.click(screen.getByTestId('decision-submit'));
		expect(await screen.findByTestId('reauth-box')).toBeTruthy();
	});
	it('sanggahan gagal antar hanya menawarkan keputusan sah', async () => {
		localStorage.setItem('ddk_admin_role', 'DISPUTE_MEDIATOR');
		vi.mocked(api.getAdminDispute).mockResolvedValue({
			...base,
			reason: 'DELIVERY_FAILED_CONTEST'
		});
		render(Page);
		const sel = (await screen.findByLabelText('Keputusan')) as HTMLSelectElement;
		expect([...sel.options].map((o) => o.value)).toEqual(['DELIVERY_FAILED_UPHELD']);
	});
	it('refund terbuka: paksa dan wanprestasi hanya untuk mediator', async () => {
		localStorage.setItem('ddk_admin_role', 'DISPUTE_MEDIATOR');
		vi.mocked(api.getAdminDispute).mockResolvedValue({
			...base,
			status: 'RESOLVED_REFUND',
			refund: {
				id: 'r1',
				status: 'SELLER_CLAIMS_PAID',
				amount: 30000,
				due_at: '2026-12-08T00:00:00Z',
				buyer_reported_not_received: true
			}
		} as unknown as typeof base);
		vi.mocked(api.markRefundDefaulted).mockResolvedValue();
		render(Page);
		expect(await screen.findByTestId('refund-reported')).toBeTruthy();
		await fireEvent.input(screen.getByLabelText('Catatan tindakan refund'), {
			target: { value: 'Terbukti' }
		});
		await fireEvent.click(screen.getByTestId('refund-defaulted'));
		expect(api.markRefundDefaulted).toHaveBeenCalledWith('r1', 'Terbukti');
	});
	it('403 dari API: penolakan akses', async () => {
		vi.mocked(api.getAdminDispute).mockRejectedValue(new ApiError(403, 'FORBIDDEN_ROLE', 'x'));
		render(Page);
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Anda tidak berhak mengakses halaman ini.'
		);
	});
});

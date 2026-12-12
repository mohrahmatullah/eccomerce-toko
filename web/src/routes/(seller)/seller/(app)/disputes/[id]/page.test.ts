import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/state', () => ({ page: { params: { id: 'd1' } } }));
vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	getDispute: vi.fn(),
	respondDispute: vi.fn(),
	markRefundPaid: vi.fn(),
	returnPickedUp: vi.fn(),
	uploadMedia: vi.fn(),
	sellerEvidenceUrl: vi.fn()
}));
import { ApiError } from '#lib/api/client.ts';
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

const base = {
	id: 'd1',
	order_id: 'o1',
	order_code: 'DDK-1',
	reason: 'DAMAGED',
	description: 'Telur pecah 4 butir',
	requested_amount: 12000,
	total_amount: 39000,
	status: 'OPEN',
	seller_deadline_at: new Date(Date.now() + 3 * 3600_000).toISOString(),
	seller_awaiting: true,
	admin_sla_at: null,
	sla_overdue: false,
	decision: null,
	decision_amount: null,
	decision_note: null,
	decided_at: null,
	return_required: false,
	return_status: 'NONE',
	seller_action: null,
	store: { id: 's', name: 'Warung' },
	created_at: '2026-12-06T00:00:00Z',
	refund: null,
	evidence: [{ id: 'e1', media_id: 'm1', side: 'BUYER', at: '2026-12-06T00:00:00Z' }],
	messages: [],
	timeline: []
} as unknown as import('#lib/api/seller.ts').DisputeDetail;

const refund: import('#lib/api/disputes.ts').RefundInfo = {
	id: 'r1',
	status: 'PENDING',
	amount: 12000,
	due_at: '2026-12-08T00:00:00Z',
	settled_at: null,
	claimed_paid_at: null,
	buyer_reported_not_received: false,
	buyer_report_note: null,
	seller_proof_media_id: null,
	note: null
};

beforeEach(() => {
	vi.resetAllMocks();
	vi.mocked(api.getDispute).mockResolvedValue(base);
	vi.mocked(api.respondDispute).mockResolvedValue({ status: 'SELLER_RESPONDED' });
});

describe('detail komplain penjual', () => {
	it('menampilkan bukti pembeli, status, dan batas waktu tanggapan', async () => {
		render(Page);
		expect(await screen.findByTestId('seller-dispute-detail')).toBeTruthy();
		expect(screen.getByTestId('dispute-status').textContent).toContain(
			'Menunggu tanggapan penjual'
		);
		expect(screen.getByTestId('dispute-deadline').textContent).toContain('untuk menanggapi');
		expect(screen.getAllByTestId('evidence-item')).toHaveLength(1);
	});
	it('setuju refund memanggil ACCEPT', async () => {
		render(Page);
		await fireEvent.click(await screen.findByTestId('dispute-accept'));
		expect(api.respondDispute).toHaveBeenCalledWith('d1', { action: 'ACCEPT' });
	});
	it('bantah wajib teks dan mengirim CONTEST', async () => {
		render(Page);
		await fireEvent.click(await screen.findByTestId('dispute-contest'));
		const submit = screen.getByTestId('dispute-contest-submit') as HTMLButtonElement;
		expect(submit.disabled).toBe(true);
		await fireEvent.input(screen.getByTestId('dispute-message'), {
			target: { value: 'Telur dikirim utuh' }
		});
		expect(submit.disabled).toBe(false);
		await fireEvent.click(submit);
		expect(api.respondDispute).toHaveBeenCalledWith('d1', {
			action: 'CONTEST',
			message: 'Telur dikirim utuh',
			media_ids: []
		});
	});
	it('sengketa sanggahan tidak punya tombol setuju', async () => {
		vi.mocked(api.getDispute).mockResolvedValue({ ...base, reason: 'DELIVERY_FAILED_CONTEST' });
		render(Page);
		await screen.findByTestId('dispute-contest');
		expect(screen.queryByTestId('dispute-accept')).toBeNull();
	});
	it('setelah membantah tampil menunggu mediasi tanpa sisa waktu', async () => {
		vi.mocked(api.getDispute).mockResolvedValue({
			...base,
			status: 'SELLER_RESPONDED',
			seller_awaiting: false
		});
		render(Page);
		expect(await screen.findByTestId('dispute-waiting')).toBeTruthy();
		expect(screen.queryByTestId('dispute-deadline')).toBeNull();
	});
	it('refund PENDING: tandai sudah dibayar butuh catatan lalu menunggu konfirmasi', async () => {
		vi.mocked(api.getDispute).mockResolvedValue({
			...base,
			status: 'RESOLVED_REFUND',
			seller_awaiting: false,
			refund
		});
		vi.mocked(api.markRefundPaid).mockResolvedValue({ status: 'SELLER_CLAIMS_PAID' });
		render(Page);
		const btn = (await screen.findByTestId('refund-mark-paid')) as HTMLButtonElement;
		expect(btn.disabled).toBe(true);
		await fireEvent.input(screen.getByLabelText('Catatan pembayaran'), {
			target: { value: 'Tunai diserahkan' }
		});
		vi.mocked(api.getDispute).mockResolvedValue({
			...base,
			status: 'RESOLVED_REFUND',
			seller_awaiting: false,
			refund: { ...refund, status: 'SELLER_CLAIMS_PAID' }
		});
		await fireEvent.click(btn);
		expect(api.markRefundPaid).toHaveBeenCalledWith('r1', {
			note: 'Tunai diserahkan',
			proof_media_id: undefined
		});
		expect(await screen.findByTestId('refund-awaiting')).toBeTruthy();
	});
	it('retur wajib: tombol sudah diambil lalu menunggu pembeli', async () => {
		vi.mocked(api.getDispute).mockResolvedValue({
			...base,
			status: 'RESOLVED_REFUND',
			seller_awaiting: false,
			refund: { ...refund, status: 'SELLER_CLAIMS_PAID' },
			return_required: true
		});
		vi.mocked(api.returnPickedUp).mockResolvedValue({});
		render(Page);
		await fireEvent.click(await screen.findByTestId('return-picked-up'));
		expect(api.returnPickedUp).toHaveBeenCalledWith('d1');
	});
	it('toko lain: data tidak ditemukan', async () => {
		vi.mocked(api.getDispute).mockRejectedValue(new ApiError(404, 'NOT_FOUND', 'x'));
		render(Page);
		expect((await screen.findByTestId('dispute-not-found')).textContent).toContain(
			'Data tidak ditemukan.'
		);
	});
});

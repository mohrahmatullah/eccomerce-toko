import { describe, expect, it } from 'vitest';
import {
	disputeLabel,
	disputeTone,
	isActive,
	reasonLabel,
	refundLabel,
	refundTone,
	remaining
} from './labels.ts';

describe('label sengketa', () => {
	it('memetakan status, alasan, dan refund ke teks Indonesia', () => {
		expect(disputeLabel('SELLER_RESPONDED')).toBe('Menunggu mediasi');
		expect(reasonLabel('DAMAGED')).toBe('Barang rusak');
		expect(refundLabel('SELLER_CLAIMS_PAID')).toBe('Menunggu konfirmasi pembeli');
		expect(disputeLabel('X')).toBe('X');
	});
	it('nada status: aktif kuning/biru, selesai hijau/netral, wanprestasi merah', () => {
		expect(disputeTone('OPEN')).toBe('warning');
		expect(disputeTone('UNDER_REVIEW')).toBe('info');
		expect(disputeTone('RESOLVED_REFUND')).toBe('success');
		expect(disputeTone('RESOLVED_REJECTED')).toBe('neutral');
		expect(refundTone('DEFAULTED')).toBe('danger');
		expect(refundTone('CONFIRMED_BY_BUYER')).toBe('success');
		expect(refundTone('PENDING')).toBe('warning');
	});
	it('isActive hanya untuk tiga status aktif', () => {
		expect(['OPEN', 'SELLER_RESPONDED', 'UNDER_REVIEW'].every(isActive)).toBe(true);
		expect(isActive('RESOLVED_REFUND')).toBe(false);
	});
	it('remaining menghitung sisa waktu dan batas habis', () => {
		const now = Date.parse('2026-12-06T10:00:00Z');
		expect(remaining('2026-12-06T13:20:00Z', now)).toBe('Sisa 3 jam 20 menit');
		expect(remaining('2026-12-06T10:15:00Z', now)).toBe('Sisa 15 menit');
		expect(remaining('2026-12-06T09:59:00Z', now)).toBe('Waktu habis');
	});
});

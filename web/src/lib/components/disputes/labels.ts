import type { Tone } from '../orders/status.ts';

export const REASON_LABEL: Record<string, string> = {
	NOT_RECEIVED: 'Barang tidak diterima',
	WRONG_ITEM: 'Barang salah',
	DAMAGED: 'Barang rusak',
	QUANTITY_SHORT: 'Jumlah kurang',
	QUALITY_BAD: 'Kualitas buruk',
	OVERCHARGED: 'Tagihan berlebih',
	DELIVERY_FAILED_CONTEST: 'Sanggahan gagal antar',
	OTHER: 'Lainnya'
};

export const DISPUTE_STATUS_LABEL: Record<string, string> = {
	OPEN: 'Menunggu tanggapan penjual',
	SELLER_RESPONDED: 'Menunggu mediasi',
	UNDER_REVIEW: 'Ditinjau admin',
	RESOLVED_REFUND: 'Refund disetujui',
	RESOLVED_REJECTED: 'Komplain ditolak',
	RESOLVED_DELIVERY_FAILED: 'Gagal antar dinyatakan sah'
};

export const REFUND_LABEL: Record<string, string> = {
	PENDING: 'Menunggu pembayaran penjual',
	SELLER_CLAIMS_PAID: 'Menunggu konfirmasi pembeli',
	CONFIRMED_BY_BUYER: 'Dikonfirmasi pembeli',
	FORCED_BY_ADMIN: 'Diselesaikan admin',
	DEFAULTED: 'Wanprestasi'
};

export const DECISION_LABEL: Record<string, string> = {
	REFUND_FULL: 'Refund penuh',
	REFUND_PARTIAL: 'Refund sebagian',
	REJECT_COMPLAINT: 'Tolak komplain',
	DELIVERY_FAILED_UPHELD: 'Gagal antar sah'
};

export const reasonLabel = (r: string): string => REASON_LABEL[r] ?? r;
export const disputeLabel = (s: string): string => DISPUTE_STATUS_LABEL[s] ?? s;
export const refundLabel = (s: string): string => REFUND_LABEL[s] ?? s;

export function disputeTone(s: string): Tone {
	if (s === 'OPEN') return 'warning';
	if (s === 'SELLER_RESPONDED' || s === 'UNDER_REVIEW') return 'info';
	if (s === 'RESOLVED_REFUND') return 'success';
	return 'neutral';
}

export function refundTone(s: string): Tone {
	if (s === 'CONFIRMED_BY_BUYER' || s === 'FORCED_BY_ADMIN') return 'success';
	if (s === 'DEFAULTED') return 'danger';
	return 'warning';
}

export const isActive = (s: string): boolean =>
	['OPEN', 'SELLER_RESPONDED', 'UNDER_REVIEW'].includes(s);

/** "Sisa 3 jam 20 menit"; lewat waktu -> "Waktu habis". */
export function remaining(iso: string, now: number = Date.now()): string {
	const ms = new Date(iso).getTime() - now;
	if (ms <= 0) return 'Waktu habis';
	const min = Math.floor(ms / 60000);
	const h = Math.floor(min / 60);
	return h > 0 ? `Sisa ${h} jam ${min % 60} menit` : `Sisa ${min} menit`;
}

export const fmtTime = (iso: string): string =>
	new Date(iso).toLocaleString('id-ID', { dateStyle: 'short', timeStyle: 'short' });

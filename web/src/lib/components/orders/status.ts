export type Tone = 'success' | 'warning' | 'danger' | 'info' | 'neutral';

export const STATUS_LABEL: Record<string, string> = {
	PENDING_SELLER: 'Menunggu penjual',
	ACCEPTED: 'Diterima',
	PREPARING: 'Disiapkan',
	OUT_FOR_DELIVERY: 'Diantar',
	DELIVERED_PAID: 'Terkirim',
	COMPLETED: 'Selesai',
	REJECTED_BY_SELLER: 'Ditolak penjual',
	CANCELLED_BY_BUYER: 'Dibatalkan pembeli',
	CANCELLED_BY_SELLER: 'Dibatalkan penjual',
	EXPIRED: 'Kedaluwarsa',
	DELIVERY_FAILED: 'Gagal antar',
	DISPUTED: 'Sengketa',
	REFUNDED: 'Dikembalikan'
};

export const statusLabel = (s: string): string => STATUS_LABEL[s] ?? s;

export function statusTone(s: string): Tone {
	if (s === 'COMPLETED' || s === 'DELIVERED_PAID') return 'success';
	if (s === 'PENDING_SELLER') return 'warning';
	if (['ACCEPTED', 'PREPARING', 'OUT_FOR_DELIVERY'].includes(s)) return 'info';
	if (['DISPUTED', 'REFUNDED'].includes(s)) return 'neutral';
	return 'danger';
}

export const rupiah = (n: number): string => 'Rp' + n.toLocaleString('id-ID');

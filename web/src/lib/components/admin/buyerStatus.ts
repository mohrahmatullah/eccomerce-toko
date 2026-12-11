export const buyerStatus: Record<
	string,
	{ label: string; tone: 'success' | 'warning' | 'danger' | 'neutral' }
> = {
	ACTIVE: { label: 'Aktif', tone: 'success' },
	SUSPENDED: { label: 'Ditangguhkan', tone: 'warning' },
	BLACKLISTED: { label: 'Diblokir', tone: 'danger' },
	PENDING_VERIFICATION: { label: 'Belum verifikasi', tone: 'neutral' },
	DELETED: { label: 'Dihapus', tone: 'neutral' }
};

// Format id-ID kanonik (NFR-08): `Rp 12.500` dan `02 Des 2026, 17.00 WIB`. Sama dengan Rust (domain::format) dan Dart.

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'Mei', 'Jun', 'Jul', 'Agu', 'Sep', 'Okt', 'Nov', 'Des'];

/** Rupiah bilangan bulat, pemisah ribuan titik: 12500 -> `Rp 12.500`. */
export function formatRupiah(amount: number): string {
	const digits = Math.abs(Math.trunc(amount)).toString();
	const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
	return `${amount < 0 ? '-' : ''}Rp ${grouped}`;
}

/** Instan UTC ke WIB (UTC+7): `2026-12-02T10:00:00Z` -> `02 Des 2026, 17.00 WIB`. */
export function formatDateTimeWib(iso: string): string {
	const t = new Date(new Date(iso).getTime() + 7 * 3_600_000);
	if (Number.isNaN(t.getTime())) return '';
	const p = (n: number) => String(n).padStart(2, '0');
	return `${p(t.getUTCDate())} ${MONTHS[t.getUTCMonth()]} ${t.getUTCFullYear()}, ${p(t.getUTCHours())}.${p(t.getUTCMinutes())} WIB`;
}

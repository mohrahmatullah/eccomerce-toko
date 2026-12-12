/** Validasi sisi klien untuk pendaftaran/pengaturan toko. Server tetap sumber kebenaran (cermin `domain::store_rules`). */

/** Kode provinsi KTP (2 digit pertama NIK) yang dikenal. */
const PROVINCES = new Set([
	11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 31, 32, 33, 34, 35, 36, 51, 52, 53, 61, 62, 63, 64, 65,
	71, 72, 73, 74, 75, 76, 81, 82, 91, 92, 93, 94, 95, 96
]);

/** NIK: 16 digit, provinsi dikenal, hari (perempuan +40) dan bulan masuk akal. */
export function validNik(nik: string): boolean {
	if (!/^\d{16}$/.test(nik)) return false;
	if (!PROVINCES.has(Number(nik.slice(0, 2)))) return false;
	let day = Number(nik.slice(6, 8));
	const month = Number(nik.slice(8, 10));
	if (day > 40) day -= 40;
	return day >= 1 && day <= 31 && month >= 1 && month <= 12;
}

export function validStoreName(name: string): boolean {
	const n = name.trim().length;
	return n >= 3 && n <= 60;
}

export function radiusInBounds(radiusM: number, minM: number, maxM: number): boolean {
	return Number.isInteger(radiusM) && radiusM >= minM && radiusM <= maxM;
}

export interface FeeTier {
	up_to_m: number;
	fee: number;
}

/** Tarif bertingkat: tidak kosong, batas jarak naik tegas, fee bulat >= 0 (Rupiah, bukan desimal). */
export function feeTiersValid(tiers: FeeTier[]): boolean {
	if (tiers.length === 0) return false;
	let prev = 0;
	for (const t of tiers) {
		if (!Number.isInteger(t.up_to_m) || !Number.isInteger(t.fee)) return false;
		if (t.up_to_m <= prev || t.fee < 0) return false;
		prev = t.up_to_m;
	}
	return true;
}

export interface HourSlot {
	weekday: number;
	open: string;
	close: string;
}

const toMin = (s: string): number | null => {
	const m = /^(\d{2}):(\d{2})$/.exec(s);
	if (!m) return null;
	const h = Number(m[1]);
	const mi = Number(m[2]);
	return h < 24 && mi < 60 ? h * 60 + mi : null;
};

/** Hari 0-6 (0 = Senin), buka < tutup, dan tidak ada slot tumpang tindih pada hari yang sama. */
export function hoursValid(slots: HourSlot[]): boolean {
	const parsed = slots.map((s) => ({ d: s.weekday, o: toMin(s.open), c: toMin(s.close) }));
	for (const p of parsed) {
		if (!Number.isInteger(p.d) || p.d < 0 || p.d > 6) return false;
		if (p.o === null || p.c === null || p.o >= p.c) return false;
	}
	for (let i = 0; i < parsed.length; i++) {
		for (let j = i + 1; j < parsed.length; j++) {
			const a = parsed[i];
			const b = parsed[j];
			if (a.d === b.d && a.o! < b.c! && b.o! < a.c!) return false;
		}
	}
	return true;
}

export interface ProductFields {
	name: string;
	price: number;
	stock: number;
	trackStock: boolean;
	photos: number;
}

/** Validasi produk di klien (cermin `ProductInput::check` di API; pesan sama, server tetap sumber kebenaran). */
export function productErrors(p: ProductFields): Record<string, string> {
	const e: Record<string, string> = {};
	const n = p.name.trim().length;
	if (n < 3 || n > 100) e.name = 'Nama produk harus 3 sampai 100 karakter.';
	if (!Number.isInteger(p.price) || p.price < 100 || p.price > 50_000_000)
		e.price = 'Harga harus antara Rp 100 dan Rp 50.000.000.';
	if (p.stock < 0) e.stock = 'Stok tidak boleh negatif.';
	else if (p.stock > 100_000 || Math.round(p.stock * 1000) !== p.stock * 1000)
		e.stock = 'Stok harus 0 sampai 100.000.';
	if (p.photos < 1) e.photos = 'Minimal 1 foto.';
	if (p.photos > 5) e.photos = 'Maksimal 5 foto.';
	return e;
}

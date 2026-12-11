import { describe, expect, it } from 'vitest';
import { formatDateTimeWib, formatRupiah } from './format';

// hardening-release-C10 (NFR-08)
describe('format id-ID', () => {
	it('Rupiah', () => {
		expect(formatRupiah(12500)).toBe('Rp 12.500');
		expect(formatRupiah(0)).toBe('Rp 0');
		expect(formatRupiah(1234567)).toBe('Rp 1.234.567');
		expect(formatRupiah(-500)).toBe('-Rp 500');
	});
	it('tanggal WIB', () => {
		expect(formatDateTimeWib('2026-12-02T10:00:00Z')).toBe('02 Des 2026, 17.00 WIB');
		expect(formatDateTimeWib('2026-12-31T20:05:00Z')).toBe('01 Jan 2027, 03.05 WIB');
	});
});

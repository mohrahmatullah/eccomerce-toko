import { describe, expect, it } from 'vitest';
import {
	feeTiersValid,
	hoursValid,
	radiusInBounds,
	validNik,
	validStoreName
} from './validation.ts';

describe('validNik', () => {
	it('menerima NIK sah (laki-laki dan perempuan +40)', () => {
		expect(validNik('3173014107900001')).toBe(true); // tgl 41 -> 1 (perempuan)
		expect(validNik('3573010101900002')).toBe(true);
	});
	it('menolak panjang, huruf, provinsi, hari dan bulan tak sah', () => {
		expect(validNik('317301410790000')).toBe(false);
		expect(validNik('31730141079000012')).toBe(false);
		expect(validNik('317301410790000a')).toBe(false);
		expect(validNik('9973014107900001')).toBe(false);
		expect(validNik('3173010001900001')).toBe(false); // hari 00
		expect(validNik('3173013213900001')).toBe(false); // bulan 13
	});
});

describe('validStoreName', () => {
	it('3 sampai 60 karakter setelah dipangkas', () => {
		expect(validStoreName('  ab  ')).toBe(false);
		expect(validStoreName('abc')).toBe(true);
		expect(validStoreName('a'.repeat(60))).toBe(true);
		expect(validStoreName('a'.repeat(61))).toBe(false);
	});
});

describe('radiusInBounds', () => {
	it('batas inklusif dan harus bilangan bulat', () => {
		expect(radiusInBounds(200, 200, 10000)).toBe(true);
		expect(radiusInBounds(10000, 200, 10000)).toBe(true);
		expect(radiusInBounds(199, 200, 10000)).toBe(false);
		expect(radiusInBounds(10001, 200, 10000)).toBe(false);
		expect(radiusInBounds(1500.5, 200, 10000)).toBe(false);
	});
});

describe('feeTiersValid', () => {
	it('batas naik tegas, fee bulat tidak negatif, tidak kosong', () => {
		expect(
			feeTiersValid([
				{ up_to_m: 1000, fee: 0 },
				{ up_to_m: 3000, fee: 5000 }
			])
		).toBe(true);
		expect(feeTiersValid([])).toBe(false);
		expect(
			feeTiersValid([
				{ up_to_m: 1000, fee: 0 },
				{ up_to_m: 1000, fee: 1 }
			])
		).toBe(false);
		expect(feeTiersValid([{ up_to_m: 1000, fee: -1 }])).toBe(false);
		expect(feeTiersValid([{ up_to_m: 1000, fee: 1500.5 }])).toBe(false);
	});
});

describe('hoursValid', () => {
	it('buka < tutup dan tanpa tumpang tindih pada hari yang sama', () => {
		expect(hoursValid([{ weekday: 0, open: '08:00', close: '17:00' }])).toBe(true);
		expect(
			hoursValid([
				{ weekday: 0, open: '08:00', close: '12:00' },
				{ weekday: 0, open: '13:00', close: '17:00' },
				{ weekday: 1, open: '08:00', close: '17:00' }
			])
		).toBe(true);
		expect(hoursValid([{ weekday: 0, open: '17:00', close: '08:00' }])).toBe(false);
		expect(hoursValid([{ weekday: 7, open: '08:00', close: '17:00' }])).toBe(false);
		expect(hoursValid([{ weekday: 0, open: '8:00', close: '17:00' }])).toBe(false);
		expect(
			hoursValid([
				{ weekday: 0, open: '08:00', close: '13:00' },
				{ weekday: 0, open: '12:00', close: '17:00' }
			])
		).toBe(false);
	});
});

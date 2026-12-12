import { describe, expect, it } from 'vitest';
import { errorMessageFor, errorMessages, fallbackErrorMessage } from './error-messages';

describe('error-messages', () => {
	it('memetakan kode galat ke pesan id-ID', () => {
		expect(errorMessageFor('NOT_FOUND')).toBe('Data tidak ditemukan.');
		expect(errorMessageFor('AUDIENCE_MISMATCH')).toBe('Token tidak berlaku untuk aplikasi ini.');
	});
	it('kode tak dikenal memakai pesan umum', () => {
		expect(errorMessageFor('KODE_BARU')).toBe(fallbackErrorMessage);
	});
	it('tidak ada pesan kosong', () => {
		for (const [code, msg] of Object.entries(errorMessages))
			expect(msg.length, code).toBeGreaterThan(0);
	});
});

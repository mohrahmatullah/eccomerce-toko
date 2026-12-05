import { ApiError } from '#lib/api/client.ts';

/** Pesan galat untuk pengguna: pesan id-ID dari server; galat jaringan diberi pesan umum. */
export const messageOf = (e: unknown): string =>
	e instanceof ApiError ? e.message : 'Tidak dapat terhubung ke server. Periksa koneksi Anda.';

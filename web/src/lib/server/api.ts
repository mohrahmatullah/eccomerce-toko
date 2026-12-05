/** Alamat API backend (server-side saja). Konfigurasi dari environment, bukan literal. */
export const apiUrl = (): string => process.env.API_URL ?? 'http://127.0.0.1:8080';

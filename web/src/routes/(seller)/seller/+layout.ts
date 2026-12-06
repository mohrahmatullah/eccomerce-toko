import { redirect } from '@sveltejs/kit';
import { readTokens } from '#lib/api/seller.ts';
import type { LayoutLoad } from './$types';

// Token penjual ada di localStorage, jadi grup ini dirender di peramban saja.
export const ssr = false;

const PUBLIC = ['/seller/login', '/seller/forgot'];

// Sesi admin (tanpa token penjual) membuka halaman penjual: halaman strike sendiri menampilkan penolakan.
const ADMIN_DENIED = ['/seller/strikes', '/seller/dashboard', '/seller/notifications'];

export const load: LayoutLoad = ({ url }) => {
	if (PUBLIC.includes(url.pathname) || readTokens()) return;
	if (ADMIN_DENIED.includes(url.pathname) && localStorage.getItem('ddk_admin_role')) return;
	redirect(307, '/seller/login');
};

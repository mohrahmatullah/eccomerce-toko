import { redirect } from '@sveltejs/kit';
import { readTokens } from '#lib/api/seller.ts';
import type { LayoutLoad } from './$types';

// Token penjual ada di localStorage, jadi grup ini dirender di peramban saja.
export const ssr = false;

const PUBLIC = ['/seller/login', '/seller/forgot'];

export const load: LayoutLoad = ({ url }) => {
	if (!PUBLIC.includes(url.pathname) && !readTokens()) redirect(307, '/seller/login');
};

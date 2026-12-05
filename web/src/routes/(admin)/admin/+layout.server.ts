import { error } from '@sveltejs/kit';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = ({ locals }) => {
	// Penjual/pembeli atau sesi habis: tidak ada data yang dikirim.
	if (locals.adminDenied) error(403, 'Anda tidak memiliki akses.');
};

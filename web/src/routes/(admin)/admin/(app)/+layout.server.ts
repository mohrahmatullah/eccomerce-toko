import { error } from '@sveltejs/kit';
import { canOpen } from '#lib/nav.ts';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = ({ locals, url }) => {
	// Sesi tidak sah: pesan yang sama dengan layout induk.
	if (locals.adminDenied) error(403, 'Anda tidak memiliki akses.');
	// URL langsung ke halaman di luar hak sub-peran: halaman "Akses ditolak" (API tetap menolak 403 FORBIDDEN_ROLE).
	if (!canOpen(locals.adminRole, url.pathname))
		error(403, 'Anda tidak memiliki izin untuk tindakan ini.');
	return { role: locals.adminRole, name: locals.adminName };
};

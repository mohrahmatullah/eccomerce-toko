// Anggaran bundel landing [DERIVED]: JS+CSS yang dimuat halaman `/` (gzip) tidak boleh melebihi batas.
// Dijalankan setelah `npm run build` (lihat `npm run budget`); melewati bila build belum ada.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { join } from 'node:path';

const LIMIT_KB = Number(process.env.LANDING_BUDGET_KB ?? 120);
const dir = 'build/client/_app/immutable';
if (!existsSync(dir)) {
	console.log('budget: build belum ada, dilewati');
	process.exit(0);
}
const html = readFileSync('build/prerendered/index.html', 'utf8');
const files = [
	...new Set([...html.matchAll(/_app\/immutable\/[^"'\s)]+\.(?:js|css)/g)].map((m) => m[0]))
];
const total = files.reduce((s, f) => {
	const p = join('build/client', f);
	return s + (existsSync(p) && statSync(p).isFile() ? gzipSync(readFileSync(p)).length : 0);
}, 0);
const kb = total / 1024;
console.log(
	`budget: landing ${kb.toFixed(1)} KB gzip dari ${files.length} berkas (batas ${LIMIT_KB} KB)`
);
if (kb > LIMIT_KB) process.exit(1);

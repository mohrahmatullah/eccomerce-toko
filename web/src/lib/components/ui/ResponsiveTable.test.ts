import { createRawSnippet } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import ResponsiveTable from './ResponsiveTable.svelte';
import type { Column } from './dataTable.ts';

type Row = { id: string; name: string; total: number; due: number };
const rows: Row[] = Array.from({ length: 30 }, (_, i) => ({
	id: `r${i}`,
	name: `Toko ${String(i).padStart(2, '0')}`,
	total: 1000 * (30 - i),
	due: 1_000_000 + i * 3_600_000
}));
const columns: Column<Row>[] = [
	{ key: 'name', label: 'Nama', sortable: true, value: (r) => r.name },
	{ key: 'total', label: 'Total', kind: 'number', sortable: true, value: (r) => r.total },
	{ key: 'st', label: 'Status', kind: 'status', value: () => 'Aktif', tone: () => 'success' },
	{ key: 'due', label: 'Sisa waktu', kind: 'remaining', value: (r) => r.due }
];
const card = createRawSnippet<[Row]>((r) => ({
	render: () => `<div data-testid="card-body">${r().name}</div>`
}));
const base = { caption: 'Uji', columns, rows, card, now: 1_000_000 };
const at = (w: number) => ((globalThis as unknown as { __vw: number }).__vw = w);

describe('ResponsiveTable lebar (>= 768 px)', () => {
	it('header lengket, baris setinggi token, angka rata kanan, status titik+teks, sisa waktu', () => {
		render(ResponsiveTable, base as never);
		expect(screen.getByTestId('dt-head').className).toContain('sticky');
		expect(document.querySelector('tbody')!.className).toContain('h-row');
		expect(screen.getAllByTestId('dt-row')).toHaveLength(25);
		expect(screen.getAllByRole('cell')[1].className).toContain('text-right');
		expect(screen.getAllByText('Aktif')[0]).toBeTruthy();
		expect(screen.getAllByTestId('dt-remaining')[0].textContent).toBe('Terlewat');
		expect(screen.getAllByTestId('dt-remaining')[1].textContent).toBe('1 j 0 m');
		expect(screen.queryByTestId('rt-cards')).toBeNull();
	});
	it('tabel tidak memaksa lebar minimum (tidak menggulir mendatar di 768)', () => {
		render(ResponsiveTable, base as never);
		expect(document.querySelector('table')!.className).not.toContain('min-w-');
	});
	it('urut menaik lalu menurun', async () => {
		render(ResponsiveTable, base as never);
		await fireEvent.click(screen.getByTestId('sort-total'));
		expect(screen.getAllByTestId('dt-row')[0].textContent).toContain('Toko 29');
		await fireEvent.click(screen.getByTestId('sort-total'));
		expect(screen.getAllByTestId('dt-row')[0].textContent).toContain('Toko 00');
	});
	it('paginasi', async () => {
		render(ResponsiveTable, base as never);
		expect(screen.getByTestId('dt-page').textContent).toContain('1 dari 2');
		await fireEvent.click(screen.getByTestId('dt-next'));
		expect(screen.getAllByTestId('dt-row')).toHaveLength(5);
		expect((screen.getByTestId('dt-next') as HTMLButtonElement).disabled).toBe(true);
	});
	it('pilihan massal dengan target sentuh 44 px', async () => {
		render(ResponsiveTable, { ...base, selectable: true } as never);
		const all = screen.getByLabelText('Pilih semua') as HTMLInputElement;
		expect(all.closest('label')!.className).toContain('size-11');
		await fireEvent.click(all);
		const boxes = screen.getAllByLabelText('Pilih baris') as HTMLInputElement[];
		expect(boxes.every((b) => b.checked)).toBe(true);
		await fireEvent.click(boxes[0]);
		expect((screen.getByLabelText('Pilih semua') as HTMLInputElement).checked).toBe(false);
	});
});

describe('ResponsiveTable sempit (< 768 px)', () => {
	it('merender daftar kartu, bukan tabel', () => {
		at(360);
		render(ResponsiveTable, base as never);
		expect(document.querySelector('table')).toBeNull();
		expect(screen.getByTestId('rt-cards')).toBeTruthy();
		expect(screen.getAllByTestId('card-body')).toHaveLength(25);
		expect(screen.getByTestId('dt-page').textContent).toContain('1 dari 2');
	});
});

describe('ResponsiveTable keadaan', () => {
	it('memuat: kerangka dengan role=status, tanpa baris data', () => {
		render(ResponsiveTable, { ...base, rows: [], loading: true } as never);
		expect(screen.getByRole('status').textContent).toContain('Memuat…');
		expect(screen.queryAllByTestId('dt-row')).toHaveLength(0);
	});
	it('memuat ulang dengan data lama: baris tetap tampil (tanpa kerangka)', () => {
		render(ResponsiveTable, { ...base, loading: true } as never);
		expect(screen.queryByRole('status')).toBeNull();
		expect(screen.getAllByTestId('dt-row')).toHaveLength(25);
	});
	it('kosong: keadaan kosong dengan saran', () => {
		render(ResponsiveTable, {
			...base,
			rows: [],
			emptyTitle: 'Belum ada pesanan',
			emptyMessage: 'Coba ubah filter.'
		} as never);
		expect(screen.getByText('Belum ada pesanan')).toBeTruthy();
		expect(screen.getByText('Coba ubah filter.')).toBeTruthy();
	});
	it('galat: pesan server dan Coba lagi; baris yang sudah tampil tidak dihapus', async () => {
		const onretry = vi.fn();
		render(ResponsiveTable, { ...base, error: 'Server sibuk (503).', onretry } as never);
		expect(screen.getByRole('alert').textContent).toContain('Server sibuk (503).');
		expect(screen.getAllByTestId('dt-row')).toHaveLength(25);
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		expect(onretry).toHaveBeenCalledOnce();
	});
	it('rowTestid menggantikan testid baris pada tabel dan kartu', () => {
		const a = render(ResponsiveTable, { ...base, rowTestid: 'x-row' } as never);
		expect(screen.getAllByTestId('x-row')).toHaveLength(25);
		a.unmount();
		at(360);
		render(ResponsiveTable, { ...base, rowTestid: 'x-row' } as never);
		expect(screen.getAllByTestId('x-row')).toHaveLength(25);
	});
	it('muat lebih banyak: tombol muncul bila onmore diberikan dan memanggilnya', async () => {
		const onmore = vi.fn();
		render(ResponsiveTable, { ...base, onmore } as never);
		await fireEvent.click(screen.getByRole('button', { name: 'Muat lebih banyak' }));
		expect(onmore).toHaveBeenCalledOnce();
	});
	it('rowAttrs menambah atribut pada baris dan kartu', () => {
		const rowAttrs = (r: Row) => ({ 'data-name': r.name });
		const a = render(ResponsiveTable, { ...base, rowAttrs } as never);
		expect(document.querySelector('tr[data-name="Toko 00"]')).toBeTruthy();
		a.unmount();
		at(360);
		render(ResponsiveTable, { ...base, rowAttrs } as never);
		expect(document.querySelector('li[data-name="Toko 00"]')).toBeTruthy();
	});
});

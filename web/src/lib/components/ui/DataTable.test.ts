import { describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import DataTable from './DataTable.svelte';
import type { Column } from './dataTable.ts';

const rows = Array.from({ length: 30 }, (_, i) => ({
	id: `r${i}`,
	name: `Toko ${String(i).padStart(2, '0')}`,
	total: 1000 * (30 - i),
	due: 1_000_000 + i * 3_600_000
}));
const columns: Column<(typeof rows)[0]>[] = [
	{ key: 'name', label: 'Nama', sortable: true, value: (r: (typeof rows)[0]) => r.name },
	{
		key: 'total',
		label: 'Total',
		kind: 'number',
		sortable: true,
		value: (r: (typeof rows)[0]) => r.total
	},
	{
		key: 'st',
		label: 'Status',
		kind: 'status',
		value: () => 'Aktif',
		tone: () => 'success'
	},
	{
		key: 'due',
		label: 'Sisa waktu',
		kind: 'remaining',
		value: (r: (typeof rows)[0]) => r.due
	}
];
const base = { caption: 'Uji', columns, rows, now: 1_000_000 };

describe('DataTable', () => {
	it('header lengket, baris 52 px, angka rata kanan, status titik+teks, sisa waktu', () => {
		render(DataTable, base as never);
		expect(screen.getByTestId('dt-head').className).toContain('sticky');
		expect(document.querySelector('tbody')!.className).toContain('h-[3.25rem]');
		expect(screen.getAllByTestId('dt-row')).toHaveLength(25);
		expect(screen.getAllByRole('cell')[1].className).toContain('text-right');
		expect(screen.getAllByText('Aktif')[0]).toBeTruthy();
		expect(screen.getAllByTestId('dt-remaining')[0].textContent).toBe('Terlewat');
		expect(screen.getAllByTestId('dt-remaining')[1].textContent).toBe('1 j 0 m');
	});
	it('urut menaik lalu menurun', async () => {
		render(DataTable, base as never);
		await fireEvent.click(screen.getByTestId('sort-total'));
		expect(screen.getAllByTestId('dt-row')[0].textContent).toContain('Toko 29');
		await fireEvent.click(screen.getByTestId('sort-total'));
		expect(screen.getAllByTestId('dt-row')[0].textContent).toContain('Toko 00');
	});
	it('paginasi', async () => {
		render(DataTable, base as never);
		expect(screen.getByTestId('dt-page').textContent).toContain('1 dari 2');
		await fireEvent.click(screen.getByTestId('dt-next'));
		expect(screen.getAllByTestId('dt-row')).toHaveLength(5);
		expect((screen.getByTestId('dt-next') as HTMLButtonElement).disabled).toBe(true);
	});
	it('pilihan massal', async () => {
		render(DataTable, { ...base, selectable: true } as never);
		await fireEvent.click(screen.getByLabelText('Pilih semua'));
		const boxes = screen.getAllByLabelText('Pilih baris') as HTMLInputElement[];
		expect(boxes.every((b) => b.checked)).toBe(true);
		await fireEvent.click(boxes[0]);
		expect((screen.getByLabelText('Pilih semua') as HTMLInputElement).checked).toBe(false);
	});
});

import { createRawSnippet } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import EmptyState from './EmptyState.svelte';
import ErrorState from './ErrorState.svelte';
import PageHeader from './PageHeader.svelte';
import Skeleton from './Skeleton.svelte';
import StatCard from './StatCard.svelte';

const snip = (text: string) =>
	createRawSnippet(() => ({ render: () => `<button>${text}</button>` }));

describe('Skeleton', () => {
	it('role=status, aria-busy, teks Memuat… untuk pembaca layar, kerangka disembunyikan', () => {
		render(Skeleton, { lines: 3 });
		const box = screen.getByRole('status');
		expect(box.getAttribute('aria-busy')).toBe('true');
		expect(box.textContent).toContain('Memuat…');
		expect(box.querySelectorAll('[aria-hidden="true"]')).toHaveLength(3);
	});
});

describe('EmptyState', () => {
	it('judul, saran, dan aksi opsional', () => {
		render(EmptyState, {
			title: 'Belum ada pesanan',
			message: 'Pesanan baru muncul di sini.',
			action: snip('Muat ulang')
		});
		expect(screen.getByText('Belum ada pesanan')).toBeTruthy();
		expect(screen.getByText('Pesanan baru muncul di sini.')).toBeTruthy();
		expect(screen.getByRole('button', { name: 'Muat ulang' })).toBeTruthy();
	});
});

describe('ErrorState', () => {
	it('role=alert dengan pesan server apa adanya; Coba lagi memanggil onretry', async () => {
		const onretry = vi.fn();
		render(ErrorState, { message: 'Server sibuk (503).', onretry });
		expect(screen.getByRole('alert').textContent).toContain('Server sibuk (503).');
		await fireEvent.click(screen.getByRole('button', { name: 'Coba lagi' }));
		expect(onretry).toHaveBeenCalledOnce();
	});
	it('tanpa onretry tidak ada tombol', () => {
		render(ErrorState, { message: 'Gagal.' });
		expect(screen.queryByRole('button')).toBeNull();
	});
});

describe('PageHeader', () => {
	it('satu h1, sub, dan slot aksi', () => {
		render(PageHeader, { title: 'Pesanan', sub: '128 pesanan', actions: snip('Ekspor CSV') });
		expect(screen.getByRole('heading', { level: 1, name: 'Pesanan' })).toBeTruthy();
		expect(screen.getByText('128 pesanan')).toBeTruthy();
		expect(screen.getByRole('button', { name: 'Ekspor CSV' })).toBeTruthy();
	});
});

describe('StatCard', () => {
	it('nilai tabular, petunjuk, dan peringatan titik + teks', () => {
		render(StatCard, {
			label: 'Macet',
			value: '3',
			alert: 'Perlu tindakan',
			testid: 'kpi-stuck',
			variant: 'admin'
		});
		expect(screen.getByTestId('kpi-stuck-value').className).toContain('tabular-nums');
		expect(screen.getByTestId('kpi-stuck-alert').textContent).toContain('Perlu tindakan');
	});
	it('varian app memakai bayangan, admin memakai garis tipis', () => {
		const a = render(StatCard, { label: 'A', value: '1', testid: 'a', variant: 'app' });
		expect(screen.getByTestId('a').className).toContain('shadow-card');
		a.unmount();
		render(StatCard, { label: 'B', value: '2', testid: 'b', variant: 'admin' });
		expect(screen.getByTestId('b').className).toContain('border-border-admin');
	});
	it('valueTestid menimpa testid nilai', () => {
		render(StatCard, {
			label: 'Pesanan',
			value: '12',
			testid: 'card',
			valueTestid: 'metric-orders'
		});
		expect(screen.getByTestId('metric-orders').textContent).toBe('12');
	});
});

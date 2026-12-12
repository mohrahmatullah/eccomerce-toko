import { createRawSnippet } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import Modal from '../admin/Modal.svelte';
import Drawer from './Drawer.svelte';
import SkipLink from './SkipLink.svelte';

const body = createRawSnippet(() => ({ render: () => '<button>Isi</button>' }));

describe('SkipLink', () => {
	it('tautan pertama ke #konten dengan teks Lewati ke konten', () => {
		render(SkipLink);
		const a = screen.getByRole('link', { name: 'Lewati ke konten' });
		expect(a.getAttribute('href')).toBe('#konten');
		expect(a.className).toContain('sr-only');
		expect(a.className).toContain('focus:not-sr-only');
	});
});

describe('Modal berbasis <dialog>', () => {
	it('terbuka sebagai dialog modal berjudul', () => {
		render(Modal, { title: 'Alasan', testid: 'm', onclose: () => undefined, children: body });
		const d = screen.getByRole('dialog', { name: 'Alasan' });
		expect(d.tagName).toBe('DIALOG');
		expect(d.hasAttribute('open')).toBe(true);
		expect(d.className).toContain('overscroll-contain');
	});
	it('peristiwa close (Esc) dan klik latar memanggil onclose', async () => {
		const onclose = vi.fn();
		render(Modal, { title: 'Alasan', testid: 'm', onclose, children: body });
		const d = screen.getByTestId('m');
		await fireEvent.click(screen.getByRole('button', { name: 'Isi' }));
		expect(onclose).not.toHaveBeenCalled();
		await fireEvent.click(d);
		expect(onclose).toHaveBeenCalledTimes(1);
		await fireEvent(d, new Event('close'));
		expect(onclose).toHaveBeenCalledTimes(2);
	});
	it('dilepas dari DOM tanpa memanggil onclose lagi', () => {
		const onclose = vi.fn();
		const { unmount } = render(Modal, { title: 'A', testid: 'm', onclose, children: body });
		unmount();
		expect(onclose).not.toHaveBeenCalled();
	});
});

describe('Drawer', () => {
	it('show() membuka dan close() menutup; menutup memanggil onclose', async () => {
		const onclose = vi.fn();
		const { component } = render(Drawer, { label: 'Menu admin', onclose, children: body });
		const d = document.querySelector('dialog')!;
		expect(d.hasAttribute('open')).toBe(false);
		(component as unknown as { show: () => void }).show();
		expect(d.hasAttribute('open')).toBe(true);
		expect(d.getAttribute('aria-label')).toBe('Menu admin');
		(component as unknown as { close: () => void }).close();
		expect(d.hasAttribute('open')).toBe(false);
		expect(onclose).toHaveBeenCalled();
	});
	it('klik latar menutup', async () => {
		const { component } = render(Drawer, { label: 'Menu', children: body });
		(component as unknown as { show: () => void }).show();
		const d = document.querySelector('dialog')!;
		await fireEvent.click(d);
		expect(d.hasAttribute('open')).toBe(false);
	});
});

import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api/seller.ts', async (orig) => ({
	...(await orig<typeof import('#lib/api/seller.ts')>()),
	listNotifications: vi.fn(),
	markNotificationRead: vi.fn(),
	subscribeWebPush: vi.fn()
}));
import * as api from '#lib/api/seller.ts';
import Page from './+page.svelte';

const row = (id: string, read = false): api.NotificationRow => ({
	id,
	title: 'Pesanan baru',
	template: 'order_baru_penjual',
	order_id: null,
	created_at: '2026-12-06T03:00:00Z',
	read
});
beforeEach(() => {
	vi.resetAllMocks();
	localStorage.clear();
});

describe('notifikasi penjual', () => {
	it('daftar dan tandai dibaca', async () => {
		vi.mocked(api.listNotifications).mockResolvedValue([row('a'), row('b', true)]);
		vi.mocked(api.markNotificationRead).mockResolvedValue({ id: 'a', read: true });
		render(Page);
		expect(await screen.findAllByTestId('notification-item')).toHaveLength(2);
		await fireEvent.click(screen.getByTestId('notification-mark'));
		expect(api.markNotificationRead).toHaveBeenCalledWith('a');
		expect(await screen.findAllByTestId('notification-read')).toHaveLength(2);
	});
	it('keadaan kosong', async () => {
		vi.mocked(api.listNotifications).mockResolvedValue([]);
		render(Page);
		expect(await screen.findByTestId('notifications-empty')).toBeTruthy();
	});
	it('suara tersimpan di perangkat', async () => {
		vi.mocked(api.listNotifications).mockResolvedValue([]);
		render(Page);
		const t = (await screen.findByTestId('sound-toggle')) as HTMLInputElement;
		expect(t.checked).toBe(true);
		await fireEvent.click(t);
		expect(localStorage.getItem('ddk_notif_sound')).toBe('off');
	});
	it('izin push ditolak: petunjuk tanpa langganan', async () => {
		vi.mocked(api.listNotifications).mockResolvedValue([]);
		vi.stubGlobal('Notification', { requestPermission: vi.fn().mockResolvedValue('denied') });
		Object.defineProperty(navigator, 'serviceWorker', { value: {}, configurable: true });
		render(Page);
		await fireEvent.click(await screen.findByTestId('enable-push'));
		expect((await screen.findByTestId('push-hint')).textContent).toContain(
			'Izin notifikasi ditolak'
		);
		expect(api.subscribeWebPush).not.toHaveBeenCalled();
		vi.unstubAllGlobals();
	});
});

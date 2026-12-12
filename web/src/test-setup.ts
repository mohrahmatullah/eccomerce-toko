// Setup vitest (jsdom). Bersihkan DOM komponen setelah tiap tes (globals tidak aktif, jadi manual).
import { cleanup } from '@testing-library/svelte';
import { afterEach } from 'vitest';

// jsdom tidak punya matchMedia: lebar jendela tiruan dibaca dari `globalThis.__vw` (default 1280).
const g = globalThis as unknown as { __vw?: number };
if (!window.matchMedia) {
	window.matchMedia = ((query: string) => {
		const evaluate = () => {
			const min = /min-width:\s*(\d+)px/.exec(query);
			const max = /max-width:\s*(\d+)px/.exec(query);
			const w = g.__vw ?? 1280;
			return (!min || w >= Number(min[1])) && (!max || w <= Number(max[1]));
		};
		return {
			get matches() {
				return evaluate();
			},
			media: query,
			addEventListener: () => undefined,
			removeEventListener: () => undefined,
			addListener: () => undefined,
			removeListener: () => undefined,
			dispatchEvent: () => false,
			onchange: null
		} as unknown as MediaQueryList;
	}) as typeof window.matchMedia;
}

// jsdom belum mengimplementasikan <dialog>.showModal()/close(): tiru perilaku dasarnya.
const dialog = window.HTMLDialogElement?.prototype;
if (dialog && !dialog.showModal) {
	dialog.showModal = function (this: HTMLDialogElement) {
		this.setAttribute('open', '');
	};
	dialog.close = function (this: HTMLDialogElement) {
		if (!this.hasAttribute('open')) return;
		this.removeAttribute('open');
		this.dispatchEvent(new Event('close'));
	};
}

afterEach(() => {
	cleanup();
	delete g.__vw;
});

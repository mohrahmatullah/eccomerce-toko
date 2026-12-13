import { afterEach, describe, expect, it, vi } from 'vitest';
import { POST } from './+server.ts';

type Ev = Parameters<typeof POST>[0];

function event(xff: string | null, clientAddress: string): Ev {
	const headers = new Headers({ 'content-type': 'application/json' });
	if (xff !== null) headers.set('x-forwarded-for', xff);
	return {
		request: new Request('http://web.test/api/v1/auth/buyer/login', {
			method: 'POST',
			headers,
			body: '{}'
		}),
		params: { path: 'v1/auth/buyer/login' },
		url: new URL('http://web.test/api/v1/auth/buyer/login'),
		getClientAddress: () => clientAddress
	} as unknown as Ev;
}

afterEach(() => vi.unstubAllGlobals());

describe('proxy /api: X-Forwarded-For', () => {
	it.each([null, '6.6.6.6', '6.6.6.6, 7.7.7.7'])(
		'memakai alamat klien dari adapter, bukan XFF kiriman klien (%s)',
		async (spoof) => {
			const fetchMock = vi.fn().mockResolvedValue(new Response('{}', { status: 200 }));
			vi.stubGlobal('fetch', fetchMock);
			await POST(event(spoof, '203.0.113.9'));
			const sent = (fetchMock.mock.calls[0]![1] as RequestInit).headers as Headers;
			expect(sent.get('x-forwarded-for')).toBe('203.0.113.9');
		}
	);
});

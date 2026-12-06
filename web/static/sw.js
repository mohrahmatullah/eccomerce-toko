// Service worker PWA penjual: shell di cache. Navigasi network-first (fallback cache saat offline),
// aset statis cache-first. API (/api/) dan non-GET tidak pernah disentuh.
const CACHE = 'ddk-shell-v1';
const SHELL = ['/', '/manifest.webmanifest', '/logo.svg', '/icons/icon.svg'];

function shouldHandle(req, origin) {
	if (req.method !== 'GET') return false;
	const u = new URL(req.url);
	return u.origin === origin && !u.pathname.startsWith('/api/');
}

function strategyFor(req) {
	return req.mode === 'navigate' ? 'network-first' : 'cache-first';
}

self.addEventListener('install', (e) => {
	e.waitUntil(
		caches
			.open(CACHE)
			.then((c) => c.addAll(SHELL))
			.then(() => self.skipWaiting())
	);
});

self.addEventListener('activate', (e) => {
	e.waitUntil(
		caches
			.keys()
			.then((ks) => Promise.all(ks.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
			.then(() => self.clients.claim())
	);
});

self.addEventListener('fetch', (e) => {
	const req = e.request;
	if (!shouldHandle(req, self.location.origin)) return;
	if (strategyFor(req) === 'network-first') {
		e.respondWith(
			fetch(req)
				.then((res) => {
					const copy = res.clone();
					caches.open(CACHE).then((c) => c.put(req, copy));
					return res;
				})
				.catch(() => caches.match(req).then((hit) => hit || caches.match('/')))
		);
	} else {
		e.respondWith(
			caches.match(req).then(
				(hit) =>
					hit ||
					fetch(req).then((res) => {
						if (res.ok) {
							const copy = res.clone();
							caches.open(CACHE).then((c) => c.put(req, copy));
						}
						return res;
					})
			)
		);
	}
});

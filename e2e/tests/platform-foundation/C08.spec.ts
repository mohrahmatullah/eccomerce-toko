import { test, expect } from '@playwright/test';

// platform-foundation-C08: /healthz dan /readyz 200 saat DB hidup. (Kasus DB mati: cargo test foundation_ops.)
test('C08 liveness dan readiness', async ({ request }) => {
  expect((await request.get('/healthz')).status()).toBe(200);
  const ready = await request.get('/readyz');
  expect(ready.status()).toBe(200);
  expect((await ready.json()).data).toMatchObject({ database: 'ok', migrations: 'ok' });
});

test('C08 /metrics dengan Basic Auth memuat metrik Prometheus', async ({ request }) => {
  const res = await request.get('/metrics', { headers: { Authorization: 'Basic ' + Buffer.from('metrics:e2e-metrics').toString('base64') } });
  expect(res.status()).toBe(200);
  expect(await res.text()).toContain('http_requests_total');
});

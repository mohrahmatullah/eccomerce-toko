import { test, expect } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { API, clientHeaders, effectCount } from '../../support/api';

// platform-foundation-E08: dua permintaan identik bersamaan -> tepat satu efek, hasil sama.
test('E08 permintaan paralel menghasilkan satu efek', async ({ request }) => {
  const label = `e08-${randomUUID()}`;
  const headers = { ...clientHeaders(), 'Idempotency-Key': randomUUID(), 'X-Test-User': randomUUID() };
  const rs = await Promise.all(
    Array.from({ length: 5 }, () => request.post(`${API}/_test/effects`, { headers, data: { label } })),
  );
  const bodies = await Promise.all(rs.map((r) => r.json()));
  for (const r of rs) expect(r.status()).toBe(200);
  for (const b of bodies) expect(b.data).toEqual(bodies[0].data);
  expect(rs.filter((r) => r.headers()['idempotent-replay'] === 'true').length).toBe(4);
  expect(await effectCount(request, label)).toBe(1);
});

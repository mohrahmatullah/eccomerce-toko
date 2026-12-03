import { test, expect } from '@playwright/test';
import { API, clientHeaders, UUID_RE, OkEnvelope } from '../../support/api';

// platform-foundation-C05: sukses memakai envelope {data, meta}; request_id sama dengan header.
test('C05 GET /public/config memakai envelope sukses', async ({ request }) => {
  const res = await request.get(`${API}/public/config`, { headers: clientHeaders() });
  expect(res.status()).toBe(200);
  const body = (await res.json()) as OkEnvelope;
  expect(body.data).toBeTruthy();
  expect(body.meta.request_id).toMatch(UUID_RE);
  expect(body.meta.next_cursor).toBeNull();
  expect(res.headers()['x-request-id']).toBe(body.meta.request_id);
});

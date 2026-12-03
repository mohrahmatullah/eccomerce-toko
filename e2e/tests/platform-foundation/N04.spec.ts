import { test, expect } from '@playwright/test';
import { API, clientHeaders, expectError } from '../../support/api';

// platform-foundation-N04: rute tak ada -> 404 NOT_FOUND; JSON rusak -> 400 VALIDATION_ERROR (id-ID, envelope).
test('N04 rute tidak ada -> NOT_FOUND', async ({ request }) => {
  const res = await request.get(`${API}/tidak-ada`, { headers: clientHeaders() });
  await expectError(res, 404, 'NOT_FOUND', 'Data tidak ditemukan.');
});

test('N04 JSON tidak valid -> VALIDATION_ERROR', async ({ request }) => {
  const res = await request.post(`${API}/_test/echo`, {
    headers: { ...clientHeaders(), 'Content-Type': 'application/json' },
    data: '{bukan json',
  });
  await expectError(res, 400, 'VALIDATION_ERROR', 'Input tidak valid.');
});

test('N04 panjang field di luar rentang -> VALIDATION_ERROR dengan details', async ({ request }) => {
  const res = await request.post(`${API}/_test/echo`, { headers: clientHeaders(), data: { name: '' } });
  const body = await expectError(res, 400, 'VALIDATION_ERROR');
  expect(body.error.details?.[0].field).toBe('name');
});

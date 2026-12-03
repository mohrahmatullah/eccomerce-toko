import { test, expect } from '@playwright/test';
import { API, clientHeaders } from '../../support/api';

// platform-foundation-M07: origin asing tidak mendapat Access-Control-Allow-Origin; origin web yang diizinkan mendapat.
test('M07 preflight dari origin asing tanpa ACAO', async ({ request }) => {
  const res = await request.fetch(`${API}/public/config`, {
    method: 'OPTIONS',
    headers: { ...clientHeaders(), Origin: 'https://evil.example', 'Access-Control-Request-Method': 'GET' },
  });
  expect(res.headers()['access-control-allow-origin']).toBeUndefined();
});

test('M07 permintaan biasa dari origin asing tanpa ACAO', async ({ request }) => {
  const res = await request.get(`${API}/public/config`, { headers: { ...clientHeaders(), Origin: 'https://evil.example' } });
  expect(res.headers()['access-control-allow-origin']).toBeUndefined();
});

test('M07 origin web yang diizinkan mendapat ACAO persis', async ({ request }) => {
  const res = await request.get(`${API}/public/config`, { headers: { ...clientHeaders(), Origin: 'http://localhost:5173' } });
  expect(res.headers()['access-control-allow-origin']).toBe('http://localhost:5173');
});

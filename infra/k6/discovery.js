// Anggaran non-fungsional FRD §7.5 pada seed 5.000 toko (platform-foundation-C14):
//   p95 discovery <= 300 ms, p95 endpoint lain <= 200 ms. Gagal bila terlampaui, dengan angka terukur.
// Jalankan lewat `bash infra/k6/run.sh` (menyiapkan DB, seed, dan API).
import http from 'k6/http';
import { check } from 'k6';

const BASE = __ENV.API_URL || 'http://127.0.0.1:8081';

export const options = {
  scenarios: {
    discovery: { executor: 'constant-vus', vus: 20, duration: '20s', exec: 'discovery' },
    other: { executor: 'constant-vus', vus: 5, duration: '20s', exec: 'other' },
  },
  thresholds: {
    'http_req_duration{endpoint:discovery}': ['p(95)<300'],
    'http_req_duration{endpoint:config}': ['p(95)<200'],
    'http_req_duration{endpoint:categories}': ['p(95)<200'],
    checks: ['rate==1'],
  },
};

function headers() {
  // IP unik per iterasi agar limit default 300/mnt per IP tidak mengganggu pengukuran
  const ip = `10.${Math.floor(Math.random() * 250) + 1}.${Math.floor(Math.random() * 250) + 1}.${Math.floor(Math.random() * 250) + 1}`;
  return { 'X-Forwarded-For': ip, 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0' };
}

export function discovery() {
  const lng = 106.6 + Math.random() * 0.4;
  const lat = -6.4 + Math.random() * 0.4;
  const res = http.get(`${BASE}/api/v1/_test/discover?lng=${lng}&lat=${lat}&radius_m=5000`, {
    headers: headers(),
    tags: { endpoint: 'discovery' },
  });
  check(res, {
    'discovery 200': (r) => r.status === 200,
    'discovery berisi toko': (r) => Array.isArray(r.json('data')) && r.json('data').length > 0,
  });
}

export function other() {
  const cfg = http.get(`${BASE}/api/v1/public/config`, { headers: headers(), tags: { endpoint: 'config' } });
  check(cfg, { 'config 200': (r) => r.status === 200 });
  const cat = http.get(`${BASE}/api/v1/public/categories`, { headers: headers(), tags: { endpoint: 'categories' } });
  check(cat, { 'categories 200': (r) => r.status === 200 });
}

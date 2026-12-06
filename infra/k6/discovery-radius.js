// discovery-radius 8.2: p95 <= 300 ms (FRD §7.5) pada 5.000 toko untuk endpoint discovery pembeli SUNGGUHAN
// (`/buyer/discover/stores` dan `/buyer/discover/products`, dengan token pembeli). Jalankan: `bash infra/k6/run-discovery.sh`.
import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE = __ENV.API_URL || 'http://127.0.0.1:8081';
const BUYERS = 20;

export const options = {
  scenarios: {
    discovery: { executor: 'constant-vus', vus: BUYERS, duration: '30s' },
  },
  thresholds: {
    'http_req_duration{endpoint:discover_stores}': ['p(95)<300'],
    'http_req_duration{endpoint:discover_products}': ['p(95)<300'],
    checks: ['rate==1'],
  },
};

const ip = () => `10.${1 + Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
const hex = (n) => Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join('');
const uuid = () => `${hex(8)}-${hex(4)}-4${hex(3)}-a${hex(3)}-${hex(12)}`;

// Satu pembeli per VU: batas laju discovery 60/menit per pengguna.
export function setup() {
  const tokens = [];
  for (let i = 0; i < BUYERS; i++) {
    const headers = { 'Content-Type': 'application/json', 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0', 'X-Device-Id': uuid(), 'X-Forwarded-For': ip() };
    const phone = `08${1000000000 + Math.floor(Math.random() * 8999999999)}`;
    http.post(`${BASE}/api/v1/auth/buyer/otp/request`, JSON.stringify({ phone, purpose: 'REGISTER' }), { headers });
    const res = http.post(
      `${BASE}/api/v1/auth/buyer/register`,
      JSON.stringify({ phone, otp_code: '123456', full_name: 'Pembeli k6', password: 'Uji-Pass-2026!', accept_tos: true }),
      { headers },
    );
    if (res.status !== 201) throw new Error(`register gagal: ${res.status} ${res.body}`);
    tokens.push({ token: res.json('data.access_token'), headers });
  }
  return { tokens };
}

export default function (data) {
  const t = data.tokens[(__VU - 1) % data.tokens.length];
  const lng = 106.7 + Math.random() * 0.2;
  const lat = -6.3 + Math.random() * 0.2;
  const h = { ...t.headers, Authorization: `Bearer ${t.token}` };
  const s = http.get(`${BASE}/api/v1/buyer/discover/stores?lat=${lat}&lng=${lng}&radius_m=5000`, { headers: h, tags: { endpoint: 'discover_stores' } });
  check(s, { 'stores 200': (r) => r.status === 200, 'stores berisi toko': (r) => r.json('data').length > 0 });
  const p = http.get(`${BASE}/api/v1/buyer/discover/products?lat=${lat}&lng=${lng}&radius_m=5000&sort=price_asc`, { headers: h, tags: { endpoint: 'discover_products' } });
  check(p, { 'products 200': (r) => r.status === 200 });
  sleep(2.2); // 2 permintaan per iterasi => <= 55/menit per pengguna
}

// cart-checkout-cod 9.2: p95 checkout <= 500 ms (FRD §7.5) untuk endpoint SUNGGUHAN: PUT keranjang, quote, dan
// POST /buyer/orders dengan Idempotency-Key. Jalankan: `bash infra/k6/run-checkout.sh`.
import http from 'k6/http';
import { check } from 'k6';

const BASE = __ENV.API_URL || 'http://127.0.0.1:8081';
const BUYERS = 30;
const ORDERS_PER_BUYER = 3; // batas order aktif = 3 dan 3 order/menit per pembeli
const LAT = -6.2001;
const LNG = 106.8166;

export const options = {
  scenarios: {
    checkout: { executor: 'per-vu-iterations', vus: BUYERS, iterations: ORDERS_PER_BUYER, maxDuration: '2m' },
  },
  thresholds: {
    'http_req_duration{endpoint:order}': ['p(95)<500'],
    'http_req_duration{endpoint:quote}': ['p(95)<500'],
    'http_req_duration{endpoint:cart}': ['p(95)<500'],
    checks: ['rate==1'],
  },
};

const ip = () => `10.${1 + Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
const hex = (n) => Array.from({ length: n }, () => Math.floor(Math.random() * 16).toString(16)).join('');
const uuid = () => `${hex(8)}-${hex(4)}-4${hex(3)}-a${hex(3)}-${hex(12)}`;
const json = (h) => ({ headers: { ...h, 'Content-Type': 'application/json' } });

export function setup() {
  const product = __ENV.PRODUCT_ID;
  const buyers = [];
  for (let i = 0; i < BUYERS; i++) {
    const base = { 'X-App-Id': 'com.daridanke.buyer', 'X-App-Version': '1.0.0', 'X-Device-Id': uuid(), 'X-Forwarded-For': ip() };
    const phone = `08${1000000000 + Math.floor(Math.random() * 8999999999)}`;
    http.post(`${BASE}/api/v1/auth/buyer/otp/request`, JSON.stringify({ phone, purpose: 'REGISTER' }), json(base));
    const reg = http.post(
      `${BASE}/api/v1/auth/buyer/register`,
      JSON.stringify({ phone, otp_code: '123456', full_name: 'Pembeli k6', password: 'Uji-Pass-2026!', accept_tos: true }),
      json(base),
    );
    if (reg.status !== 201) throw new Error(`register gagal: ${reg.status} ${reg.body}`);
    const h = { ...base, Authorization: `Bearer ${reg.json('data.access_token')}` };
    const addr = http.post(
      `${BASE}/api/v1/buyer/addresses`,
      JSON.stringify({ label: 'Rumah', recipient_name: 'Budi', recipient_phone: '+628123456789', address_text: 'Jl. Beban 1', lat: LAT, lng: LNG }),
      json(h),
    );
    if (addr.status !== 201) throw new Error(`alamat gagal: ${addr.status} ${addr.body}`);
    buyers.push({ h, address: addr.json('data.id'), product });
  }
  return { buyers };
}

const fix = () => ({ lat: LAT, lng: LNG, accuracy_m: 8, is_mock: false, provider: 'fused', captured_at: new Date().toISOString() });

export default function (data) {
  const b = data.buyers[(__VU - 1) % data.buyers.length];
  const put = http.put(`${BASE}/api/v1/buyer/cart/items/${b.product}`, JSON.stringify({ qty: 1.5 }), { ...json(b.h), tags: { endpoint: 'cart' } });
  check(put, { 'keranjang 200': (r) => r.status === 200 });
  const q = http.post(
    `${BASE}/api/v1/buyer/checkout/quote`,
    JSON.stringify({ address_id: b.address, gps: fix() }),
    { headers: { ...json(b.h).headers, 'X-Integrity-Token': 'STUB-OK' }, tags: { endpoint: 'quote' } },
  );
  check(q, { 'quote 200 layak': (r) => r.status === 200 && r.json('data.eligibility.eligible') === true });
  const o = http.post(
    `${BASE}/api/v1/buyer/orders`,
    JSON.stringify({ quote_id: q.json('data.quote_id'), gps: fix() }),
    { headers: { ...json(b.h).headers, 'X-Integrity-Token': 'STUB-OK', 'Idempotency-Key': uuid() }, tags: { endpoint: 'order' } },
  );
  check(o, { 'order 201': (r) => r.status === 201 });
}

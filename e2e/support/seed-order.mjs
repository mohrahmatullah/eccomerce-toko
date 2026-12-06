// order-lifecycle-handover 6.2: menyemai penjual, pembeli, toko, dan satu pesanan pada tahap tertentu untuk flow Maestro.
// Pakai: node e2e/support/seed-order.mjs <pending|accepted400|preparing|out|out-expired|out-wait5|delivered|disputed>
// Keluaran: baris KEY=VALUE (dipakai scripts/e2e-orders.sh sebagai `maestro -e`). Butuh backend E2E di :8080 dan psql.
// Pesanan dan titik toko berada di titik yang sama dengan lokasi emulator (`adb emu geo fix`), jadi dispatch dan serah-terima dalam jangkauan.
import { execFileSync } from 'node:child_process';
import { randomInt, randomUUID } from 'node:crypto';

const API = process.env.E2E_API ?? 'http://127.0.0.1:8080/api/v1';
const DB = process.env.E2E_DATABASE_URL ?? 'postgres://daridanke:daridanke@localhost:5433/daridanke_e2e';
const LAT = -6.2001;
const LNG = 106.8166;
const PASSWORD = 'Uji-Pass-2026!';
const stage = process.argv[2] ?? 'pending';

const sql = (q) => execFileSync('psql', [DB, '-tAqc', q], { encoding: 'utf8' }).trim();
const hex = (n) => [...Array(n)].map(() => randomInt(16).toString(16)).join('');
const headers = (app, token) => ({
  'Content-Type': 'application/json',
  'X-App-Id': app,
  'X-App-Version': '1.0.0',
  'X-Device-Id': `${hex(8)}-${hex(4)}-4${hex(3)}-a${hex(3)}-${hex(12)}`,
  'X-Forwarded-For': `10.${randomInt(1, 250)}.${randomInt(1, 250)}.${randomInt(1, 250)}`,
  'X-Integrity-Token': 'STUB-OK',
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
});

async function call(method, path, app, token, body) {
  const r = await fetch(`${API}${path}`, { method, headers: headers(app, token), body: body ? JSON.stringify(body) : undefined });
  const text = await r.text();
  if (!r.ok) throw new Error(`${method} ${path} -> ${r.status} ${text}`);
  return text ? JSON.parse(text).data : null;
}

async function register(role) {
  const app = role === 'seller' ? 'com.daridanke.seller' : 'com.daridanke.buyer';
  const phone = `0812${randomInt(10_000_000, 99_999_999)}`;
  const h = headers(app);
  const base = `${API}/auth/${role}`;
  let r = await fetch(`${base}/otp/request`, { method: 'POST', headers: h, body: JSON.stringify({ phone, purpose: 'REGISTER' }) });
  if (!r.ok) throw new Error(`otp ${r.status} ${await r.text()}`);
  r = await fetch(`${base}/register`, {
    method: 'POST',
    headers: h,
    body: JSON.stringify({ phone, otp_code: '123456', full_name: `Uji ${role}`, password: PASSWORD, accept_tos: true }),
  });
  if (!r.ok) throw new Error(`register ${r.status} ${await r.text()}`);
  const d = (await r.json()).data;
  return { phone, token: d.access_token, id: d.user.id };
}

const seller = await register('seller');
const buyer = await register('buyer');
const storeId = randomUUID();
const orderId = randomUUID();
const n = randomInt(100000, 999999);
const code = `DDK-20261206-${n}`;
sql(`INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-0000000000d1', 'Sayur Pesanan', 'sayur-pesanan') ON CONFLICT DO NOTHING`);
sql(
  `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
    `VALUES ('${storeId}', '${seller.id}', 'Toko Pesanan ${n}', 'toko-pesanan-${n}', 'Jl. Uji', ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0)`,
);
const productId = randomUUID();
sql(
  `INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) ` +
    `VALUES ('${productId}', '${storeId}', '00000000-0000-0000-7000-0000000000d1', 'Tomat Pesanan', 18000, 'kg', 0.5, 0.5, true, 20, 'ACTIVE')`,
);
sql(
  `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, ` +
    `delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key, expires_at) VALUES ` +
    `('${orderId}', '${code}', 's${n}', '${buyer.id}', '${storeId}', 'PENDING_SELLER', 27000, 3000, 30000, 'Budi', '+628123456789', 'Jl. Mawar 5', ` +
    `ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, ` +
    `ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, 3000, 0, gen_random_uuid(), now() + interval '30 minutes')`,
);
sql(
  `INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total) VALUES (gen_random_uuid(), '${orderId}', '${productId}', 'Tomat Pesanan', 'kg', 18000, 1.5, 27000)`,
);

const gps = () => ({ lat: LAT, lng: LNG, accuracy_m: 8, is_mock: false, provider: 'fused', captured_at: new Date().toISOString() });
const S = (path, body = {}) => call('POST', `/seller/orders/${orderId}/${path}`, 'com.daridanke.seller', seller.token, body);

if (stage !== 'pending') {
  await S('accept', { version: 1 });
  if (stage === 'accepted400') sql(`UPDATE orders SET accepted_at = now() - interval '400 seconds' WHERE id='${orderId}'`);
  if (stage !== 'accepted400') await S('preparing');
  if (stage.startsWith('out') || stage === 'delivered' || stage === 'disputed') await S('dispatch', { gps: gps() });
  if (stage === 'delivered' || stage === 'disputed') {
    // disputes-refunds: PIN asli dibaca dari sisi pembeli, lalu penjual menyelesaikan serah-terima.
    const { pin } = await call('GET', `/buyer/orders/${orderId}/handover`, 'com.daridanke.buyer', buyer.token);
    await S('deliver', { pin, gps: gps() });
  }
  if (stage === 'disputed') {
    const r = await fetch(`${API}/buyer/orders/${orderId}/disputes`, {
      method: 'POST',
      headers: { ...headers('com.daridanke.buyer', buyer.token), 'Idempotency-Key': randomUUID() },
      body: JSON.stringify({ reason: 'NOT_RECEIVED', description: 'Barang tidak pernah sampai ke rumah', requested_amount: 30000 }),
    });
    if (!r.ok) throw new Error(`dispute ${r.status} ${await r.text()}`);
  }
  if (stage === 'out-expired') sql(`UPDATE order_handovers SET expires_at = now() - interval '1 minute' WHERE order_id='${orderId}'`);
  if (stage === 'out-wait5') {
    await S('location', { gps: gps() });
    sql(`UPDATE orders SET seller_arrived_at = now() - interval '5 minutes' WHERE id='${orderId}'`);
  }
}

const out = {
  BUYER_PHONE: buyer.phone,
  SELLER_PHONE: seller.phone,
  PASSWORD,
  ORDER_ID: orderId,
  ORDER_CODE: code,
  BUYER_TOKEN: buyer.token,
  SELLER_TOKEN: seller.token,
};
for (const [k, v] of Object.entries(out)) console.log(`${k}=${v}`);

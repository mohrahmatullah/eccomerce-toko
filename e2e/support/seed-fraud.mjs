// fraud-reputation 6.2: menyemai akun untuk flow Maestro. Pakai: node e2e/support/seed-fraud.mjs <strikes|strikes-empty|cod-blocked|cod-ok>
// Keluaran: baris KEY=VALUE (dipakai scripts/e2e-fraud.sh sebagai `maestro -e`). Butuh backend E2E di :8080 dan psql.
// Toko berada di titik emulator (`adb emu geo fix`), sehingga quote checkout dalam jangkauan.
import { execFileSync } from 'node:child_process';
import { randomInt, randomUUID } from 'node:crypto';

const API = process.env.E2E_API ?? 'http://127.0.0.1:8080/api/v1';
const DB = process.env.E2E_DATABASE_URL ?? 'postgres://daridanke:daridanke@localhost:5433/daridanke_e2e';
const LAT = -6.2001;
const LNG = 106.8166;
const PASSWORD = 'Uji-Pass-2026!';
const stage = process.argv[2] ?? 'strikes';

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
  return { phone, token: d.access_token, id: d.user.id, headers: h };
}

const out = { PASSWORD };

if (stage === 'strikes' || stage === 'strikes-empty') {
  const seller = await register('seller');
  const storeId = randomUUID();
  const n = randomInt(100000, 999999);
  sql(
    `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
      `VALUES ('${storeId}', '${seller.id}', 'Toko Strike ${n}', 'toko-strike-${n}', 'Jl. Uji', ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0)`,
  );
  if (stage === 'strikes') {
    for (let i = 0; i < 2; i++) {
      sql(
        `INSERT INTO strikes (id, target, user_id, code, points, expires_at, created_by) VALUES (gen_random_uuid(), 'SELLER', '${seller.id}', 'SELLER_TIMEOUT', 1, now() + interval '90 days', 'SYSTEM')`,
      );
    }
  }
  out.SELLER_PHONE = seller.phone;
} else {
  const seller = await register('seller');
  const buyer = await register('buyer');
  const storeId = randomUUID();
  const productId = randomUUID();
  const n = randomInt(100000, 999999);
  sql(`INSERT INTO categories (id, name, slug) VALUES ('00000000-0000-0000-7000-0000000000f1', 'Sayur Fraud', 'sayur-fraud') ON CONFLICT DO NOTHING`);
  sql(
    `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
      `VALUES ('${storeId}', '${seller.id}', 'Toko COD ${n}', 'toko-cod-${n}', 'Jl. Uji', ST_Project(ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, 300, radians(90))::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0)`,
  );
  sql(
    `INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) ` +
      `VALUES ('${productId}', '${storeId}', '00000000-0000-0000-7000-0000000000f1', 'Tomat COD', 18000, 'kg', 0.5, 0.5, true, 100, 'ACTIVE')`,
  );
  const call = async (method, path, body) => {
    const r = await fetch(`${API}${path}`, { method, headers: { ...buyer.headers, Authorization: `Bearer ${buyer.token}` }, body: JSON.stringify(body) });
    if (!r.ok) throw new Error(`${method} ${path} -> ${r.status} ${await r.text()}`);
  };
  await call('POST', '/buyer/addresses', {
    label: 'Rumah', recipient_name: 'Budi Uji', recipient_phone: '+628123456789', address_text: 'Jl. Melati 12', lat: LAT, lng: LNG,
  });
  await call('PUT', `/buyer/cart/items/${productId}`, { qty: 1.5 });
  sql(`INSERT INTO buyer_profiles (user_id) VALUES ('${buyer.id}') ON CONFLICT DO NOTHING`);
  if (stage === 'cod-blocked') {
    sql(`UPDATE buyer_profiles SET cod_blocked_until = '2026-12-09 03:00+00' WHERE user_id='${buyer.id}'`);
  }
  out.BUYER_PHONE = buyer.phone;
  out.BLOCKED_UNTIL_TEXT = 'COD Anda diblokir sampai 09 Des 2026';
}
for (const [k, v] of Object.entries(out)) console.log(`${k}=${v}`);

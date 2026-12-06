// seller-landing-dashboard 7m: menyemai penjual untuk flow Maestro. Pakai: node e2e/support/seed-workspace.mjs <dashboard|notifications>
// Keluaran: baris KEY=VALUE (dipakai scripts/e2e-workspace.sh sebagai `maestro -e`). Butuh backend E2E di :8080 dan psql.
import { execFileSync } from 'node:child_process';
import { randomInt, randomUUID } from 'node:crypto';

const API = process.env.E2E_API ?? 'http://127.0.0.1:8080/api/v1';
const DB = process.env.E2E_DATABASE_URL ?? 'postgres://daridanke:daridanke@localhost:5433/daridanke_e2e';
const LAT = -6.2001;
const LNG = 106.8166;
const PASSWORD = 'Uji-Pass-2026!';
const stage = process.argv[2] ?? 'dashboard';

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
const seller = await register('seller');
const buyer = await register('buyer');
const storeId = randomUUID();
const n = randomInt(100000, 999999);
sql(
  `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) ` +
    `VALUES ('${storeId}', '${seller.id}', 'Toko Dasbor ${n}', 'toko-dasbor-${n}', 'Jl. Uji', ST_SetSRID(ST_MakePoint(${LNG}, ${LAT}), 4326)::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 0)`,
);

if (stage === 'dashboard') {
  const order = (status, delivered) =>
    sql(
      `INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key, delivered_at) ` +
        `SELECT gen_random_uuid(), 'DDK-W-' || substr(md5(random()::text),1,10), substr(md5(random()::text),1,8), '${buyer.id}', '${storeId}', '${status}', 27000, 3000, 30000, 'B', '+6281200000001', 'Jl', location, location, location, 3000, 100, gen_random_uuid(), ${delivered ? 'now()' : 'NULL'} FROM stores WHERE id='${storeId}'`,
    );
  order('DELIVERED_PAID', true);
  order('PENDING_SELLER', false);
  order('AUTO_CANCELLED', false);
} else {
  ['order_baru_penjual', 'pengingat_pesanan'].forEach((t, i) =>
    sql(
      `INSERT INTO notification_outbox (id, channel, to_user_id, to_address, template, params, created_at) VALUES (gen_random_uuid(), 'FCM', '${seller.id}', 'tok-${i}', '${t}', '{}', now() - interval '${i} minutes')`,
    ),
  );
}
out.SELLER_PHONE = seller.phone;
for (const [k, v] of Object.entries(out)) console.log(`${k}=${v}`);

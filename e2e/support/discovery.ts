// discovery-radius 6.1: toko dan produk relatif ke pusat acak per tes (dibuat lewat SQL, tanpa data bersama).
import { randomInt, randomUUID } from 'node:crypto';
import { sql } from './api';

export interface Centre {
  lat: number;
  lng: number;
}

/** Pusat acak di wilayah Indonesia; tiap tes punya pusat sendiri sehingga tidak saling melihat toko. */
export function centre(): Centre {
  return { lat: -8 + Math.random() * 12, lng: 96 + Math.random() * 44 };
}

export const here = (c: Centre, extra = ''): string => `lat=${c.lat}&lng=${c.lng}${extra}`;

export interface StoreOpts {
  name?: string;
  radius?: number;
  status?: string;
  open?: boolean;
  feeMode?: 'FREE' | 'FLAT' | 'TIERED';
  tiers?: Array<{ up_to_m: number; fee: number }>;
  rating?: number;
}

/** Toko `distM` meter di timur pusat; pemilik penjual sintetis. */
export function storeAt(c: Centre, distM: number, o: StoreOpts = {}): string {
  const owner = randomUUID();
  const id = randomUUID();
  const n = randomInt(100000, 999999999);
  sql(
    `INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ('${owner}', 'SELLER', '+62${n}${randomInt(10, 99)}', 'x', 'Penjual Uji', 'ACTIVE')`,
  );
  const tiers = o.tiers ? `'${JSON.stringify(o.tiers)}'::jsonb` : 'NULL';
  sql(
    `INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_tiers, rating_avg, rating_count) ` +
      `VALUES ('${id}', '${owner}', '${o.name ?? `Toko ${id.slice(0, 8)}`}', 's-${id}', 'Jl. Uji 1', ` +
      `ST_Project(ST_SetSRID(ST_MakePoint(${c.lng}, ${c.lat}), 4326)::geography, ${distM}, radians(90))::geography, ` +
      `${o.radius ?? 3000}, '${o.status ?? 'ACTIVE'}', ${o.open ?? true}, '${o.feeMode ?? 'FREE'}', ${tiers}, ${o.rating ?? 'NULL'}, ${o.rating ? 3 : 0})`,
  );
  return id;
}

export function category(name = 'Sayur & Buah'): string {
  const id = randomUUID();
  sql(`INSERT INTO categories (id, name, slug) VALUES ('${id}', '${name}', 'k-${id}')`);
  return id;
}

export function productIn(
  store: string,
  cat: string,
  name: string,
  price: number,
  o: { track?: boolean; stock?: number; status?: string } = {},
): string {
  const id = randomUUID();
  sql(
    `INSERT INTO products (id, store_id, category_id, name, price, unit, track_stock, stock, status) VALUES ('${id}', '${store}', '${cat}', '${name}', ${price}, 'kg', ${o.track ?? true}, ${o.stock ?? 10}, '${o.status ?? 'ACTIVE'}')`,
  );
  return id;
}

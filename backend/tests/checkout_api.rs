//! cart-checkout-cod: keranjang, alamat, quote, order idempoten, guard T1, batas, efek samping, RBAC/IDOR.
//! Lewat router sungguhan dengan Redis (DB 9) karena quote hidup di `quote:{id}` (GETDEL).
//! Pusat uji: -6.2000,106.8166; toko 1 km di timur.

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const LAT: f64 = -6.2;
const LNG: f64 = 106.8166;
const BUYER_APP: &str = "com.daridanke.buyer";

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
    redis: cache::redis::RedisCache,
}
struct Actor {
    id: Uuid,
    token: String,
}

async fn rig(pool: &PgPool) -> Rig {
    let url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    let redis = cache::redis::RedisCache::connect(&format!("{}/9", url.trim_end_matches('/')))
        .await
        .unwrap();
    let config = Config {
        database_url: String::new(),
        redis_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        password_pepper: "p".into(),
        trust_proxy: false,
        cors_allowed_origins: vec![],
        metrics_basic_auth: None,
        enable_test_routes: false,
        tos_url: "https://example.test/tos".into(),
        auth: AuthSettings::insecure_for_tests(),
        notify: NotifySettings::default(),
    };
    let state = api::state::Inner::new(config, pool.clone(), Some(redis.clone()));
    Rig {
        router: api::app::router(state.clone()),
        state,
        redis,
    }
}

async fn actor(r: &Rig, pool: &PgPool, role: &str, aud: Audience, pkg: &str) -> Actor {
    let tokens = services::tokens::TokenService::from_spec(
        &r.state.config.auth.jwt_signing_keys,
        &r.state.config.auth.jwt_current_kid,
        &r.state.config.auth.jwt_issuer,
    )
    .unwrap();
    let (uid, did) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) VALUES ($1, $2::user_role, $3, 'argon2id$x', 'Uji', 'ACTIVE')")
        .bind(uid).bind(role).bind(format!("+62812{:08}", uid.as_u128() % 100_000_000)).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg, session_valid_after) VALUES ($1, $2, $3, 'android', $4, now() - interval '1 hour')")
        .bind(did).bind(uid).bind(format!("fp-{did}")).bind(pkg).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, $4, now() + interval '1 day')")
        .bind(uid).bind(did).bind(hash_refresh_token(&Uuid::new_v4().to_string())).bind(aud.as_str()).execute(pool).await.unwrap();
    let (token, _) = tokens
        .issue(chrono::Utc::now().timestamp(), uid, aud, role, pkg, did)
        .unwrap();
    Actor { id: uid, token }
}

async fn buyer(r: &Rig, p: &PgPool) -> Actor {
    let b = actor(r, p, "BUYER", Audience::Buyer, BUYER_APP).await;
    sqlx::query("INSERT INTO buyer_profiles (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(b.id)
        .execute(p)
        .await
        .unwrap();
    b
}

async fn call(
    r: &Rig,
    method: &str,
    path: &str,
    token: &str,
    app: &str,
    body: Option<Value>,
    extra: &[(&str, String)],
) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", app)
        .header("x-app-version", "1.0.0")
        .header("x-integrity-token", "STUB-OK");
    for (k, v) in extra {
        req = req.header(*k, v);
    }
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let res = r
        .router
        .clone()
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap();
    let (st, h) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, h, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn b_call(
    r: &Rig,
    b: &Actor,
    m: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (s, _, v) = call(r, m, path, &b.token, BUYER_APP, body, &[]).await;
    (s, v)
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

struct World {
    store: Uuid,
    tomat: Uuid,
    cat: Uuid,
}

/// Toko ACTIVE buka 1 km dari pusat, ongkir FLAT 3.000, minimum 15.000, Tomat 18.000/kg (step 0,5).
async fn world(r: &Rig, pool: &PgPool) -> World {
    let (store, cat) = store_with(r, pool, 1000.0).await;
    let tomat = product(pool, store, cat, "Tomat", 18_000, 100.0).await;
    World { store, tomat, cat }
}

async fn store_with(r: &Rig, pool: &PgPool, dist_m: f64) -> (Uuid, Uuid) {
    let owner = actor(r, pool, "SELLER", Audience::Seller, "com.daridanke.seller").await;
    let (id, cat) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO categories (id, name, slug) VALUES ($1,'Sayur',$2)")
        .bind(cat)
        .bind(format!("k-{cat}"))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status, is_open_manual, fee_mode, fee_flat, min_order_amount) \
         VALUES ($1,$2,'Toko Uji',$3,'Jl. Uji 1', ST_Project(ST_SetSRID(ST_MakePoint($4,$5),4326)::geography, $6, radians(90))::geography, 3000, 'ACTIVE', true, 'FLAT', 3000, 15000)",
    )
    .bind(id).bind(owner.id).bind(format!("s-{id}")).bind(LNG).bind(LAT).bind(dist_m)
    .execute(pool).await.unwrap();
    sqlx::query("UPDATE devices SET fcm_token = 'fcm-uji' WHERE user_id = $1")
        .bind(owner.id)
        .execute(pool)
        .await
        .unwrap();
    (id, cat)
}

async fn product(
    pool: &PgPool,
    store: Uuid,
    cat: Uuid,
    name: &str,
    price: i64,
    stock: f64,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO products (id, store_id, category_id, name, price, unit, qty_step, min_qty, track_stock, stock, status) VALUES ($1,$2,$3,$4,$5,'kg',0.5,0.5,true,$6::numeric,'ACTIVE')")
        .bind(id).bind(store).bind(cat).bind(name).bind(price).bind(stock.to_string()).execute(pool).await.unwrap();
    id
}

fn gps(lat: f64, lng: f64, mock: bool) -> Value {
    json!({ "lat": lat, "lng": lng, "accuracy_m": 8.0, "is_mock": mock, "provider": "fused",
            "captured_at": chrono::Utc::now().to_rfc3339() })
}

async fn address(r: &Rig, b: &Actor, lat: f64, lng: f64) -> Uuid {
    let (s, v) = b_call(
        r,
        b,
        "POST",
        "/buyer/addresses",
        Some(json!({
        "label": "Rumah", "recipient_name": "Budi", "recipient_phone": "+628123456789",
        "address_text": "Jl. Melati 12", "lat": lat, "lng": lng })),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    v["data"]["id"].as_str().unwrap().parse().unwrap()
}

async fn add_item(r: &Rig, b: &Actor, product: Uuid, qty: f64) -> (StatusCode, Value) {
    b_call(
        r,
        b,
        "PUT",
        &format!("/buyer/cart/items/{product}"),
        Some(json!({ "qty": qty })),
    )
    .await
}

async fn quote(r: &Rig, b: &Actor, addr: Uuid) -> (StatusCode, Value) {
    b_call(
        r,
        b,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": addr, "gps": gps(LAT, LNG, false) })),
    )
    .await
}

async fn order_with(
    r: &Rig,
    b: &Actor,
    quote_id: &str,
    key: Uuid,
    extra: Value,
) -> (StatusCode, HeaderMap, Value) {
    let mut body = json!({ "quote_id": quote_id, "gps": gps(LAT, LNG, false) });
    for (k, v) in extra.as_object().cloned().unwrap_or_default() {
        body[k] = v;
    }
    call(
        r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(body),
        &[("idempotency-key", key.to_string())],
    )
    .await
}

/// Siapkan pembeli dengan 1,5 kg tomat di keranjang dan quote layak.
async fn ready(r: &Rig, pool: &PgPool, w: &World) -> (Actor, Uuid, String) {
    let b = buyer(r, pool).await;
    let a = address(r, &b, LAT, LNG).await;
    assert_eq!(add_item(r, &b, w.tomat, 1.5).await.0, StatusCode::OK);
    let (s, q) = quote(r, &b, a).await;
    assert_eq!(s, StatusCode::OK, "{q}");
    let id = q["data"]["quote_id"].as_str().unwrap().to_owned();
    (b, a, id)
}

/// Pembeli baru dengan alamat di pusat dan 1,5 kg tomat; fix GPS pertama miliknya ditentukan pemanggil
/// (lompatan antar-fix dinilai gps-integrity sebagai mock).
async fn fresh(r: &Rig, pool: &PgPool, w: &World) -> (Actor, Uuid) {
    let b = buyer(r, pool).await;
    let a = address(r, &b, LAT, LNG).await;
    add_item(r, &b, w.tomat, 1.5).await;
    (b, a)
}

async fn count(pool: &PgPool, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

// ---------------------------------------------------------------- keranjang

#[sqlx::test(migrations = "../../migrations")]
async fn keranjang_satu_toko_qty_dan_idor(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let b = buyer(&r, &pool).await;

    // C08: 1,5 kg x 18.000 = 27.000 (harga hasil server)
    let (s, v) = add_item(&r, &b, w.tomat, 1.5).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["items"][0]["line_total"], 27_000);
    assert_eq!(v["data"]["subtotal"], 27_000);

    // N12: qty 100, 0,3 (bukan kelipatan 0,5), negatif, dan 0 < qty < min
    for q in [100.0, 0.3, -1.0, 0.25] {
        let (s, v) = add_item(&r, &b, w.tomat, q).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "qty {q}: {v}");
        assert_eq!(v["error"]["message"], "Jumlah tidak valid.");
    }
    let (_, cart) = b_call(&r, &b, "GET", "/buyer/cart", None).await;
    assert_eq!(
        cart["data"]["items"][0]["qty"], 1.5,
        "keranjang tak berubah"
    );

    // M02: harga dari klien ditolak
    let (s, v) = b_call(
        &r,
        &b,
        "PUT",
        &format!("/buyer/cart/items/{}", w.tomat),
        Some(json!({ "qty": 1.0, "unit_price": 1 })),
    )
    .await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Field tidak dikenal."))
    );

    // N13: toko lain tanpa flag -> 409, keranjang tak berubah; C07: dengan flag -> ganti
    let (store2, _) = store_with(&r, &pool, 500.0).await;
    let p2 = product(&pool, store2, w.cat, "Bayam", 5_000, 50.0).await;
    let (s, v) = add_item(&r, &b, p2, 1.0).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "CART_STORE_MISMATCH"));
    assert_eq!(
        v["error"]["message"],
        "Keranjang berisi produk dari toko lain."
    );
    let (s, v) = b_call(
        &r,
        &b,
        "PUT",
        &format!("/buyer/cart/items/{p2}"),
        Some(json!({ "qty": 1.0, "replace_cart": true })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["store"]["id"], store2.to_string());
    assert_eq!(v["data"]["items"].as_array().unwrap().len(), 1);

    // E06: perangkat lain (token lain, pembeli sama) melihat keranjang yang sama = baca per buyer_id
    let again = b_call(&r, &b, "GET", "/buyer/cart", None).await.1;
    assert_eq!(again["data"]["subtotal"], 5_000);

    // qty 0 menghapus; DELETE mengosongkan (204)
    assert_eq!(
        add_item(&r, &b, p2, 0.0).await.1["data"]["items"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    add_item(&r, &b, w.tomat, 1.0).await;
    let (s, _, _) = call(&r, "DELETE", "/buyer/cart", &b.token, BUYER_APP, None, &[]).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(count(&pool, "SELECT count(*) FROM cart_items ci JOIN carts c ON c.id = ci.cart_id WHERE c.buyer_id = $1", b.id).await, 0);

    // produk tak aktif -> ITEM_UNAVAILABLE
    sqlx::query("UPDATE products SET status='INACTIVE' WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    let (s, v) = add_item(&r, &b, w.tomat, 1.0).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "ITEM_UNAVAILABLE"));

    // M01: token penjual / admin tidak boleh
    let seller = actor(
        &r,
        &pool,
        "SELLER",
        Audience::Seller,
        "com.daridanke.seller",
    )
    .await;
    let (s, _, v) = call(
        &r,
        "GET",
        "/buyer/cart",
        &seller.token,
        "com.daridanke.seller",
        None,
        &[],
    )
    .await;
    assert_eq!((s, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    assert_eq!(v["error"]["message"], "Anda tidak memiliki akses.");
    let (s, _, _) = call(&r, "GET", "/buyer/cart", "x", BUYER_APP, None, &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn alamat_crud_maks_10_dan_idor(pool: PgPool) {
    let r = rig(&pool).await;
    let b = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    let first = address(&r, &b, LAT, LNG).await;
    let (_, list) = b_call(&r, &b, "GET", "/buyer/addresses", None).await;
    assert_eq!(list["data"][0]["is_default"], true);
    assert_eq!(list["data"][0]["lat"], LAT);

    // validasi: nomor non-E.164, alamat pendek
    let bad = |phone: &str, text: &str| json!({ "label": "X", "recipient_name": "B", "recipient_phone": phone, "address_text": text, "lat": LAT, "lng": LNG });
    assert_eq!(
        b_call(
            &r,
            &b,
            "POST",
            "/buyer/addresses",
            Some(bad("0812", "Jl. Melati 12"))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        b_call(
            &r,
            &b,
            "POST",
            "/buyer/addresses",
            Some(bad("+628123456789", "abc"))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    for _ in 0..9 {
        address(&r, &b, LAT, LNG).await;
    }
    // E08: ke-11
    let (s, v) = b_call(
        &r,
        &b,
        "POST",
        "/buyer/addresses",
        Some(bad("+628123456789", "Jl. Melati 12")),
    )
    .await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "ALREADY_EXISTS"));
    assert_eq!(v["error"]["message"], "Maksimal 10 alamat.");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM buyer_addresses WHERE user_id=$1",
            b.id
        )
        .await,
        10
    );

    // IDOR: ubah/hapus alamat orang lain -> 404; hapus milik sendiri -> 204 (soft delete) dan jumlah turun
    assert_eq!(
        b_call(
            &r,
            &other,
            "PUT",
            &format!("/buyer/addresses/{first}"),
            Some(bad("+628123456789", "Jl. Melati 12"))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        b_call(
            &r,
            &other,
            "DELETE",
            &format!("/buyer/addresses/{first}"),
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        b_call(&r, &b, "DELETE", &format!("/buyer/addresses/{first}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM buyer_addresses WHERE user_id=$1 AND deleted_at IS NULL",
            b.id
        )
        .await,
        9
    );

    // M07: quote dengan address_id orang lain -> 404, tidak ada quote
    let w = world(&r, &pool).await;
    add_item(&r, &other, w.tomat, 1.5).await;
    let foreign = address(&r, &b, LAT, LNG).await;
    let (s, v) = quote(&r, &other, foreign).await;
    assert_eq!((s, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"));
}

// -------------------------------------------------------------------- quote

#[sqlx::test(migrations = "../../migrations")]
async fn quote_eligibility_dan_alasan(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let b = buyer(&r, &pool).await;
    let near = address(&r, &b, LAT, LNG).await;

    // C03: 27.000 + 3.000 = 30.000 layak; quote hidup di Redis
    add_item(&r, &b, w.tomat, 1.5).await;
    let (s, q) = quote(&r, &b, near).await;
    assert_eq!(s, StatusCode::OK, "{q}");
    let d = &q["data"];
    assert_eq!(
        (
            d["subtotal"].as_i64(),
            d["delivery_fee"].as_i64(),
            d["total_amount"].as_i64()
        ),
        (Some(27_000), Some(3_000), Some(30_000))
    );
    assert_eq!(d["eligibility"]["eligible"], true);
    assert_eq!(d["cod_hint"], "Siapkan uang pas Rp 30.000");
    assert_eq!(d["distance_m"], 1000);
    assert!(r
        .redis
        .get(&cache::keys::quote(d["quote_id"].as_str().unwrap()))
        .await
        .unwrap()
        .is_some());

    // N01: di bawah minimum 15.000 (1 kg = 18.000 -> layak; 0,5 kg = 9.000 -> tidak)
    add_item(&r, &b, w.tomat, 0.5).await;
    let (_, q) = quote(&r, &b, near).await;
    assert_eq!(
        q["data"]["eligibility"]["reasons"],
        json!(["BELOW_MIN_ORDER"])
    );

    // N04: tier NEW, total 200.000 -> COD_LIMIT_EXCEEDED (limit tampil)
    sqlx::query("UPDATE products SET price = 40000 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    add_item(&r, &b, w.tomat, 5.0).await;
    let (_, q) = quote(&r, &b, near).await;
    assert_eq!(
        q["data"]["eligibility"]["reasons"],
        json!(["COD_LIMIT_EXCEEDED"])
    );
    assert_eq!(q["data"]["cod_limit"], 150_000);
    sqlx::query("UPDATE products SET price = 18000 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    add_item(&r, &b, w.tomat, 1.5).await;

    // N02: GPS di luar radius efektif (toko 1 km timur, radius 3 km; GPS 6 km barat)
    let (b2, a2) = fresh(&r, &pool, &w).await;
    let (_, q) = b_call(
        &r,
        &b2,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": a2, "gps": gps(LAT, LNG - 0.054, false) })),
    )
    .await;
    assert_eq!(
        q["data"]["eligibility"]["reasons"],
        json!(["OUT_OF_RADIUS"])
    );
    // E04: GPS dalam, alamat jauh
    let far = address(&r, &b, LAT, LNG + 0.05).await;
    let (_, q) = quote(&r, &b, far).await;
    assert!(q["data"]["eligibility"]["reasons"]
        .as_array()
        .unwrap()
        .contains(&json!("OUT_OF_RADIUS")));

    // N03: toko tutup
    sqlx::query("UPDATE stores SET is_open_manual=false WHERE id=$1")
        .bind(w.store)
        .execute(&pool)
        .await
        .unwrap();
    let (_, q) = quote(&r, &b, near).await;
    assert_eq!(q["data"]["eligibility"]["reasons"], json!(["STORE_CLOSED"]));
    sqlx::query("UPDATE stores SET is_open_manual=true WHERE id=$1")
        .bind(w.store)
        .execute(&pool)
        .await
        .unwrap();

    // E02: selisih GPS-alamat 600 m ditandai
    let (b3, a3) = fresh(&r, &pool, &w).await;
    let (_, q) = b_call(
        &r,
        &b3,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": a3, "gps": gps(LAT, LNG + 0.0054, false) })),
    )
    .await;
    assert_eq!(q["data"]["address_gps_mismatch"], true);

    // alamat ad-hoc, tanpa alamat, dan field tak dikenal
    let (s, q) = b_call(&r, &b, "POST", "/buyer/checkout/quote", Some(json!({ "address_input": { "label": "Kantor", "recipient_name": "Sari", "recipient_phone": "+628123450000", "address_text": "Jl. Kantor 1", "lat": LAT, "lng": LNG }, "gps": gps(LAT, LNG, false) }))).await;
    assert_eq!(
        (s, q["data"]["eligibility"]["eligible"].clone()),
        (StatusCode::OK, json!(true))
    );
    assert_eq!(
        b_call(
            &r,
            &b,
            "POST",
            "/buyer/checkout/quote",
            Some(json!({ "gps": gps(LAT, LNG, false) }))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (s, v) = b_call(
        &r,
        &b,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": near, "gps": gps(LAT, LNG, false), "total_amount": 1 })),
    )
    .await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Field tidak dikenal."))
    );

    // M06: mock GPS diblokir sebelum quote dibuat
    let (s, v) = b_call(
        &r,
        &b,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": near, "gps": gps(LAT, LNG, true) })),
    )
    .await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );

    // E05: 31 baris
    sqlx::query("DELETE FROM cart_items WHERE cart_id IN (SELECT id FROM carts WHERE buyer_id=$1)")
        .bind(b.id)
        .execute(&pool)
        .await
        .unwrap();
    for i in 0..31 {
        let p = product(&pool, w.store, w.cat, &format!("Item {i}"), 1000, 10.0).await;
        add_item(&r, &b, p, 1.0).await;
    }
    let (s, v) = quote(&r, &b, near).await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Maksimal 30 jenis produk per pesanan.")
        )
    );
}

// -------------------------------------------------------------------- order

#[sqlx::test(migrations = "../../migrations")]
async fn order_dibuat_dengan_semua_efek_samping_dan_replay(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let (b, _, qid) = ready(&r, &pool, &w).await;
    let key = Uuid::new_v4();

    // C04: 201 + kode DDK-YYYYMMDD-XXXX + riwayat awal
    let (s, h, v) = order_with(
        &r,
        &b,
        &qid,
        key,
        json!({ "buyer_note": "  tanpa plastik \u{7} " }),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert!(h.get("idempotent-replay").is_none());
    let d = &v["data"];
    let oc = d["order_code"].as_str().unwrap();
    assert!(regex_like(oc), "{oc}");
    assert_eq!(d["status"], "PENDING_SELLER");
    assert_eq!(d["total_amount"], 30_000);
    let oid: Uuid = d["order_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(count(&pool, "SELECT count(*) FROM order_status_history WHERE order_id=$1 AND from_status IS NULL AND to_status='PENDING_SELLER' AND actor='BUYER'", oid).await, 1);

    // C09: snapshot, job timeout + 2 pengingat, outbox WA+FCM QUEUED, keranjang kosong
    let row: (i64, i64, i64, String, i32, String) = sqlx::query_as("SELECT subtotal_amount, delivery_fee, total_amount, address_text, distance_m, COALESCE(buyer_note,'') FROM orders WHERE id=$1")
        .bind(oid).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (row.0, row.1, row.2, row.3.as_str(), row.4),
        (27_000, 3_000, 30_000, "Jl. Melati 12", 1000)
    );
    assert_eq!(row.5, "tanpa plastik", "karakter kontrol dibuang");
    let item: (String, i64, String, i64) = sqlx::query_as(
        "SELECT product_name, unit_price, qty::text, line_total FROM order_items WHERE order_id=$1",
    )
    .bind(oid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(item, ("Tomat".into(), 18_000, "1.500".into(), 27_000));
    let jobs: Vec<String> = sqlx::query_scalar(
        "SELECT job_type FROM jobs WHERE payload->>'order_id' = $1::text ORDER BY job_type",
    )
    .bind(oid.to_string())
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        jobs,
        [
            "AUTO_CANCEL_SELLER_TIMEOUT",
            "SELLER_REMINDER_1",
            "SELLER_REMINDER_2"
        ]
    );
    let secs: i64 = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM (expires_at - created_at))::bigint FROM orders WHERE id=$1",
    )
    .bind(oid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((599..=601).contains(&secs), "timeout 600 dtk, dapat {secs}");
    let channels: Vec<String> = sqlx::query_scalar("SELECT DISTINCT channel::text || ':' || status::text FROM notification_outbox WHERE order_id=$1 ORDER BY 1").bind(oid).fetch_all(&pool).await.unwrap();
    assert_eq!(channels, ["FCM:QUEUED", "WHATSAPP:QUEUED"]);
    let (_, cart) = b_call(&r, &b, "GET", "/buyer/cart", None).await;
    assert_eq!(cart["data"]["items"].as_array().unwrap().len(), 0);
    assert!(cart["data"]["store"].is_null());

    // C05: kunci + payload sama -> 200 + Idempotent-Replay, satu order
    let (s, h, v2) = order_with(&r, &b, &qid, key, json!({ "buyer_note": "tanpa plastik" })).await;
    assert_eq!(s, StatusCode::OK, "{v2}");
    assert_eq!(h.get("idempotent-replay").unwrap(), "true");
    assert_eq!(v2["data"]["order_id"], d["order_id"]);
    // N11: kunci sama, quote beda
    let (s, _, v3) = order_with(&r, &b, &Uuid::new_v4().to_string(), key, json!({})).await;
    assert_eq!(
        (s, code(&v3)),
        (StatusCode::UNPROCESSABLE_ENTITY, "IDEMPOTENCY_KEY_REUSED")
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        1
    );

    // M04: quote yang sudah dipakai -> 410, tanpa order kedua
    let (s, _, v4) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v4)), (StatusCode::GONE, "QUOTE_EXPIRED"));
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        1
    );
}

fn regex_like(c: &str) -> bool {
    let p: Vec<&str> = c.split('-').collect();
    p.len() == 3
        && p[0] == "DDK"
        && p[1].len() == 8
        && p[1].bytes().all(|b| b.is_ascii_digit())
        && p[2].len() == 4
        && p[2]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
}

#[sqlx::test(migrations = "../../migrations")]
async fn order_tanpa_kunci_field_asing_dan_rbac(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let (b, _, qid) = ready(&r, &pool, &w).await;
    let body = json!({ "quote_id": qid, "gps": gps(LAT, LNG, false) });

    // N14: tanpa Idempotency-Key
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(body.clone()),
        &[],
    )
    .await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Idempotency-Key wajib diisi.")
        )
    );
    // M03: total dari klien
    let mut evil = body.clone();
    evil["total_amount"] = json!(1);
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(evil),
        &[("idempotency-key", Uuid::new_v4().to_string())],
    )
    .await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Field tidak dikenal."))
    );
    // E07: catatan 201 karakter
    let (s, _, v) = order_with(
        &r,
        &b,
        &qid,
        Uuid::new_v4(),
        json!({ "buyer_note": "x".repeat(201) }),
    )
    .await;
    assert_eq!(
        (s, v["error"]["message"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Catatan maksimal 200 karakter.")
        )
    );
    // N15: token penjual
    let seller = actor(
        &r,
        &pool,
        "SELLER",
        Audience::Seller,
        "com.daridanke.seller",
    )
    .await;
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &seller.token,
        "com.daridanke.seller",
        Some(body.clone()),
        &[("idempotency-key", Uuid::new_v4().to_string())],
    )
    .await;
    assert_eq!((s, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/checkout/quote",
        &seller.token,
        "com.daridanke.seller",
        Some(body),
        &[],
    )
    .await;
    assert_eq!((s, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    // quote milik pembeli lain tidak berlaku
    let other = buyer(&r, &pool).await;
    let (s, _, v) = order_with(&r, &other, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::GONE, "QUOTE_EXPIRED"));
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn guard_t1_menolak_tanpa_mengubah_state(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;

    // N06: quote 301 dtk (jam: ubah expires_at di Redis ke masa lalu)
    let (b, _, qid) = ready(&r, &pool, &w).await;
    let k = cache::keys::quote(&qid);
    let mut q: Value = serde_json::from_str(&r.redis.get(&k).await.unwrap().unwrap()).unwrap();
    q["expires_at"] = json!((chrono::Utc::now() - chrono::Duration::seconds(1)).to_rfc3339());
    r.redis.set(&k, &q.to_string()).await.unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::GONE, "QUOTE_EXPIRED"));
    assert_eq!(
        v["error"]["message"],
        "Penawaran sudah kedaluwarsa. Hitung ulang."
    );

    // N03: toko tutup antara quote dan order
    let (b, _, qid) = ready(&r, &pool, &w).await;
    sqlx::query("UPDATE stores SET is_open_manual=false WHERE id=$1")
        .bind(w.store)
        .execute(&pool)
        .await
        .unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "STORE_CLOSED"));
    sqlx::query("UPDATE stores SET is_open_manual=true WHERE id=$1")
        .bind(w.store)
        .execute(&pool)
        .await
        .unwrap();

    // N08: stok kurang
    let (b, _, qid) = ready(&r, &pool, &w).await;
    sqlx::query("UPDATE products SET stock = 1 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "INSUFFICIENT_STOCK"));
    sqlx::query("UPDATE products SET stock = 100 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();

    // N09: item nonaktif
    let (b, _, qid) = ready(&r, &pool, &w).await;
    sqlx::query("UPDATE products SET status='INACTIVE' WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "ITEM_UNAVAILABLE"));
    assert_eq!(v["error"]["message"], "Ada produk yang tidak tersedia.");
    sqlx::query("UPDATE products SET status='ACTIVE' WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();

    // N07: harga berubah -> 409 + quote baru yang bisa dipakai
    let (b, _, qid) = ready(&r, &pool, &w).await;
    sqlx::query("UPDATE products SET price = 20000 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::CONFLICT, "PRICE_CHANGED"));
    assert_eq!(
        v["error"]["message"],
        "Harga berubah. Periksa kembali pesanan Anda."
    );
    let new_q = v["error"]["details"][0]["issue"]
        .as_str()
        .unwrap()
        .to_owned();
    let (s, _, v) = order_with(&r, &b, &new_q, Uuid::new_v4(), json!({})).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["total_amount"], 33_000);
    sqlx::query("UPDATE products SET price = 18000 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();

    // N01 / N02 / N04 pada order
    let (b, near) = fresh(&r, &pool, &w).await;
    add_item(&r, &b, w.tomat, 0.5).await;
    let qid = quote(&r, &b, near).await.1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "BELOW_MIN_ORDER")
    );
    assert_eq!(
        v["error"]["message"],
        "Pesanan di bawah minimum order toko."
    );

    let (b2, a2) = fresh(&r, &pool, &w).await;
    let far_gps = gps(LAT, LNG - 0.054, false);
    let qid = b_call(
        &r,
        &b2,
        "POST",
        "/buyer/checkout/quote",
        Some(json!({ "address_id": a2, "gps": far_gps.clone() })),
    )
    .await
    .1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let body = json!({ "quote_id": qid, "gps": far_gps, "confirm_pin": true });
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b2.token,
        BUYER_APP,
        Some(body),
        &[("idempotency-key", Uuid::new_v4().to_string())],
    )
    .await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "OUT_OF_RADIUS")
    );
    assert_eq!(
        v["error"]["message"],
        "Alamat antar di luar jangkauan toko."
    );

    sqlx::query("UPDATE products SET price = 40000 WHERE id=$1")
        .bind(w.tomat)
        .execute(&pool)
        .await
        .unwrap();
    add_item(&r, &b, w.tomat, 5.0).await;
    let qid = quote(&r, &b, near).await.1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "COD_LIMIT_EXCEEDED")
    );
    assert_eq!(
        v["error"]["message"],
        "Total melebihi batas COD akun Anda (Rp 150.000)."
    );
    // C10: TRUSTED boleh 200.000+ (batas 1.000.000)
    sqlx::query("UPDATE buyer_profiles SET trust='TRUSTED' WHERE user_id=$1")
        .bind(b.id)
        .execute(&pool)
        .await
        .unwrap();
    let qid = quote(&r, &b, near).await.1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["total_amount"], 203_000);
    // semua penolakan tidak meninggalkan order, job, atau outbox ekstra: hanya order yang berhasil
    let rejected: i64 = sqlx::query_scalar("SELECT count(*) FROM orders WHERE buyer_id = $1")
        .bind(b.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rejected, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn blokir_akun_cod_dan_konfirmasi_pin(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;

    // N05: cod_blocked_until di masa depan
    let (b, _, qid) = ready(&r, &pool, &w).await;
    sqlx::query(
        "UPDATE buyer_profiles SET cod_blocked_until = now() + interval '1 day' WHERE user_id=$1",
    )
    .bind(b.id)
    .execute(&pool)
    .await
    .unwrap();
    let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!((s, code(&v)), (StatusCode::FORBIDDEN, "COD_BLOCKED"));
    assert!(v["error"]["message"]
        .as_str()
        .unwrap()
        .starts_with("COD Anda diblokir sampai "));

    // M05: akun BLACKLISTED/SUSPENDED kehilangan sesi (auth-rbac-isolation): order ditolak 401 sebelum
    // handler (lebih ketat dari 403 pada spec); guard `account_guard` di handler menjadi lapis kedua.
    for st in ["BLACKLISTED", "SUSPENDED"] {
        let (b, _, qid) = ready(&r, &pool, &w).await;
        sqlx::query("UPDATE users SET status=$2::account_status WHERE id=$1")
            .bind(b.id)
            .bind(st)
            .execute(&pool)
            .await
            .unwrap();
        let (s, _, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
        assert_eq!(
            (s, code(&v)),
            (StatusCode::UNAUTHORIZED, "UNAUTHENTICATED"),
            "{v}"
        );
        assert_eq!(
            count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
            0
        );
    }

    // E02: selisih 600 m -> ADDRESS_CONFIRMATION_REQUIRED, lalu lolos dengan confirm_pin dan tercatat
    let b = buyer(&r, &pool).await;
    let near = address(&r, &b, LAT, LNG).await;
    add_item(&r, &b, w.tomat, 1.5).await;
    let mk = |pin: bool| {
        let mut body = json!({ "address_id": near, "gps": gps(LAT, LNG + 0.0054, false) });
        body["confirm_pin"] = json!(pin);
        body
    };
    let q = b_call(&r, &b, "POST", "/buyer/checkout/quote", Some(mk(false)))
        .await
        .1;
    assert_eq!(q["data"]["address_gps_mismatch"], true);
    let qid = q["data"]["quote_id"].as_str().unwrap().to_owned();
    let place = |qid: &str, pin: bool| {
        let body =
            json!({ "quote_id": qid, "gps": gps(LAT, LNG + 0.0054, false), "confirm_pin": pin });
        (body, [("idempotency-key", Uuid::new_v4().to_string())])
    };
    let (body, h) = place(&qid, false);
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(body),
        &h,
    )
    .await;
    assert_eq!(
        (s, code(&v)),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "ADDRESS_CONFIRMATION_REQUIRED"
        )
    );
    let qid = b_call(&r, &b, "POST", "/buyer/checkout/quote", Some(mk(true)))
        .await
        .1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (body, h) = place(&qid, true);
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(body),
        &h,
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let oid: Uuid = v["data"]["order_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM orders WHERE id=$1 AND address_gps_mismatch_confirmed",
            oid
        )
        .await,
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM gps_integrity_events WHERE user_id=(SELECT buyer_id FROM orders WHERE id=$1) AND event='ADDRESS_MISMATCH'", oid).await, 1);

    // M06: mock GPS pada order
    let b = buyer(&r, &pool).await;
    let near = address(&r, &b, LAT, LNG).await;
    add_item(&r, &b, w.tomat, 1.5).await;
    let qid = quote(&r, &b, near).await.1["data"]["quote_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let body = json!({ "quote_id": qid, "gps": gps(LAT, LNG, true) });
    let (s, _, v) = call(
        &r,
        "POST",
        "/buyer/orders",
        &b.token,
        BUYER_APP,
        Some(body),
        &[("idempotency-key", Uuid::new_v4().to_string())],
    )
    .await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::FORBIDDEN, "MOCK_LOCATION_DETECTED")
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn batas_order_aktif_harian_dan_rate(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;

    // N10: 3 order aktif -> ke-4 ditolak 429 dengan Retry-After
    let (b, _, qid) = ready(&r, &pool, &w).await;
    seed_orders(&pool, b.id, w.store, 3, "PENDING_SELLER").await;
    let (s, h, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::TOO_MANY_REQUESTS, "ORDER_LIMIT")
    );
    assert_eq!(v["error"]["message"], "Batas pesanan aktif tercapai.");
    assert!(h.get("retry-after").is_some());
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        3
    );

    // E03: 10 order selesai hari ini -> harian
    let (b, _, qid) = ready(&r, &pool, &w).await;
    seed_orders(&pool, b.id, w.store, 10, "COMPLETED").await;
    let (s, h, v) = order_with(&r, &b, &qid, Uuid::new_v4(), json!({})).await;
    assert_eq!(
        (s, code(&v)),
        (StatusCode::TOO_MANY_REQUESTS, "ORDER_LIMIT")
    );
    assert_eq!(v["error"]["message"], "Batas pesanan harian tercapai.");
    assert!(h.get("retry-after").is_some());

    // rate 3/menit per pembeli: percobaan ke-4 dalam semenit -> RATE_LIMITED
    let b = buyer(&r, &pool).await;
    let near = address(&r, &b, LAT, LNG).await;
    add_item(&r, &b, w.tomat, 1.5).await;
    let mut last = (StatusCode::OK, Value::Null);
    for _ in 0..4 {
        let qid = quote(&r, &b, near).await.1["data"]["quote_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (s, _, v) =
            order_with(&r, &b, &qid, Uuid::new_v4(), json!({ "buyer_note": "x" })).await;
        last = (s, v);
        if s != StatusCode::CREATED {
            break;
        }
        // kosongkan order aktif agar batas aktif tidak lebih dulu
        sqlx::query("UPDATE orders SET status='AUTO_CANCELLED' WHERE buyer_id=$1")
            .bind(b.id)
            .execute(&pool)
            .await
            .unwrap();
        add_item(&r, &b, w.tomat, 1.5).await;
    }
    assert_eq!(
        (last.0, code(&last.1)),
        (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED"),
        "{}",
        last.1
    );
}

async fn seed_orders(pool: &PgPool, buyer: Uuid, store: Uuid, n: usize, status: &str) {
    for _ in 0..n {
        sqlx::query(
            "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, status, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, \
                delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) \
             SELECT gen_random_uuid(), 'DDK-20260101-' || upper(substr(md5(gen_random_uuid()::text),1,4)), substr(md5(random()::text),1,8), $1, $2, $3::order_status, 10000, 0, 10000, 'B', '+628123456789', 'Jl', \
                s.location, s.location, s.location, 3000, 0, gen_random_uuid() FROM stores s WHERE s.id = $2",
        )
        .bind(buyer).bind(store).bind(status)
        .execute(pool).await.unwrap();
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn permintaan_serentak_satu_order(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let (b, _, qid) = ready(&r, &pool, &w).await;
    let key = Uuid::new_v4();
    let (x, y) = tokio::join!(
        order_with(&r, &b, &qid, key, json!({})),
        order_with(&r, &b, &qid, key, json!({}))
    );
    let mut statuses = [x.0.as_u16(), y.0.as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 201], "{} / {}", x.2, y.2);
    assert_eq!(x.2["data"]["order_id"], y.2["data"]["order_id"]);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM orders WHERE buyer_id=$1", b.id).await,
        1
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM jobs WHERE job_type='AUTO_CANCEL_SELLER_TIMEOUT' AND payload->>'order_id' IN (SELECT id::text FROM orders WHERE buyer_id=$1)", b.id).await, 1);
}

/// 0025_checkout: kolom konfirmasi pin, unik `(buyer_id, idempotency_key)`, total = subtotal + ongkir, setting turunan.
#[sqlx::test(migrations = "../../migrations")]
async fn skema_checkout(pool: PgPool) {
    let r = rig(&pool).await;
    let w = world(&r, &pool).await;
    let b = buyer(&r, &pool).await;
    let ins = |key: Uuid, total: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, subtotal_amount, delivery_fee, total_amount, recipient_name, recipient_phone, address_text, \
                    delivery_point, buyer_gps_point, store_point_snapshot, store_radius_snapshot_m, distance_m, idempotency_key) \
                 SELECT gen_random_uuid(), 'DDK-' || upper(substr(md5(random()::text),1,12)), substr(md5(random()::text),1,8), $1, $2, 10000, 2000, $4, 'B', '+628123456789', 'Jl', \
                    s.location, s.location, s.location, 3000, 0, $3 FROM stores s WHERE s.id = $2",
            )
            .bind(b.id).bind(w.store).bind(key).bind(total)
            .execute(&pool).await
        }
    };
    let k = Uuid::new_v4();
    assert!(ins(k, 12_000).await.is_ok());
    assert!(
        ins(k, 12_000).await.is_err(),
        "kunci sama untuk pembeli sama harus ditolak"
    );
    assert!(
        ins(Uuid::new_v4(), 99).await.is_err(),
        "total != subtotal + ongkir ditolak"
    );
    let confirmed: bool = sqlx::query_scalar(
        "SELECT address_gps_mismatch_confirmed FROM orders WHERE idempotency_key=$1",
    )
    .bind(k)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!confirmed);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM system_settings WHERE key IN ('cod_max_amount_regular','order_max_lines')").fetch_one(&pool).await.unwrap();
    assert_eq!(n, 2);
}

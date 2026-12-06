//! catalog-products: CRUD produk, stok cepat, status massal, kategori, moderasi, IDOR/RBAC lewat router sungguhan
//! (tanpa soket, tanpa Redis; DB sumber kebenaran).

use api::config::{AuthSettings, Config, NotifySettings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use services::tokens::{hash_refresh_token, Audience};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct Rig {
    router: axum::Router,
    state: api::state::AppState,
}
struct Actor {
    id: Uuid,
    token: String,
}
struct Admin {
    token: String,
    csrf: String,
}

fn rig(pool: &PgPool) -> Rig {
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
    let state = api::state::Inner::new(config, pool.clone(), None);
    Rig {
        router: api::app::router(state.clone()),
        state,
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

async fn seller(r: &Rig, p: &PgPool) -> Actor {
    actor(r, p, "SELLER", Audience::Seller, "com.daridanke.seller").await
}

async fn admin(r: &Rig, pool: &PgPool, role: &str) -> Admin {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role, admin_role, email, password_hash, full_name, status) VALUES ($1, 'ADMIN', $2::admin_role, $3, 'x', 'Admin Uji', 'ACTIVE')")
        .bind(id).bind(role).bind(format!("{id}@uji.test")).execute(pool).await.unwrap();
    let device = Uuid::new_v4();
    sqlx::query("INSERT INTO devices (id, user_id, device_fingerprint, platform, app_pkg) VALUES ($1,$2,'fp-admin','web','web-admin')")
        .bind(device).bind(id).execute(pool).await.unwrap();
    let raw = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO refresh_tokens (id, user_id, device_id, family_id, token_hash, audience, expires_at) VALUES (gen_random_uuid(), $1, $2, gen_random_uuid(), $3, 'daridanke-admin-web', now() + interval '1 day')")
        .bind(id).bind(device).bind(hash_refresh_token(&raw)).execute(pool).await.unwrap();
    let ctx = r
        .state
        .auth
        .admin_authenticate(&raw)
        .await
        .expect("sesi admin hidup");
    Admin {
        token: raw,
        csrf: ctx.csrf_token,
    }
}

async fn store(pool: &PgPool, owner: Uuid, status: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO stores (id, owner_id, name, slug, address_text, location, delivery_radius_m, status) VALUES ($1,$2,'Warung Uji',$3,'Jl. Uji 1', ST_SetSRID(ST_MakePoint(106.83, -6.18), 4326)::geography, 1500, $4::store_status)")
        .bind(id).bind(owner).bind(format!("w-{id}")).bind(status).execute(pool).await.unwrap();
    id
}

async fn category(pool: &PgPool, parent: Option<Uuid>, prohibited: bool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO categories (id, parent_id, name, slug, is_prohibited) VALUES ($1,$2,'Kat Uji',$3,$4)")
        .bind(id).bind(parent).bind(format!("kat-{id}")).bind(prohibited).execute(pool).await.unwrap();
    id
}

async fn photo(pool: &PgPool, owner: Uuid, verified: bool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, verified_at) VALUES ($1,$2,'PRODUCT',$3,'image/jpeg',1000, CASE WHEN $4 THEN now() END)")
        .bind(id).bind(owner).bind(format!("p/{id}")).bind(verified).execute(pool).await.unwrap();
    id
}

async fn send(r: &Rig, req: Request<Body>) -> (StatusCode, Value) {
    let res = r.router.clone().oneshot(req).await.unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn call(
    r: &Rig,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("x-app-id", "com.daridanke.seller")
        .header("x-app-version", "1.0.0")
        .header("content-type", "application/json")
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap();
    send(r, req).await
}

async fn acall(
    r: &Rig,
    method: &str,
    path: &str,
    a: &Admin,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("cookie", format!("ddk_admin={}", a.token))
        .header("x-app-id", "web-admin")
        .header("x-csrf-token", &a.csrf)
        .header("content-type", "application/json")
        .body(Body::from(
            body.map(|b| b.to_string()).unwrap_or_else(|| "{}".into()),
        ))
        .unwrap();
    send(r, req).await
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}
fn msg(v: &Value) -> &str {
    v["error"]["message"].as_str().unwrap_or("")
}

struct Fx {
    r: Rig,
    s: Actor,
    store: Uuid,
    cat: Uuid,
}

async fn fx(pool: &PgPool) -> Fx {
    let r = rig(pool);
    let s = seller(&r, pool).await;
    let st = store(pool, s.id, "ACTIVE").await;
    let cat = category(pool, None, false).await;
    Fx {
        r,
        s,
        store: st,
        cat,
    }
}

async fn body(pool: &PgPool, f: &Fx) -> Value {
    json!({
        "name": "Tomat Segar", "description": "Merah", "category_id": f.cat, "price": 12000, "unit": "kg",
        "qty_step": 0.5, "min_qty": 0.5, "track_stock": true, "stock": 12.5,
        "media_ids": [photo(pool, f.s.id, true).await],
    })
}

async fn make(pool: &PgPool, f: &Fx) -> String {
    let b = body(pool, f).await;
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    v["data"]["product"]["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../../migrations")]
async fn c01_e01_produk_valid_kg_setengah_tersimpan_numeric(pool: PgPool) {
    let f = fx(&pool).await;
    let b = body(&pool, &f).await;
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let p = &v["data"]["product"];
    assert_eq!(
        (
            p["status"].as_str(),
            p["stock"].as_f64(),
            p["sold_out"].as_bool()
        ),
        (Some("ACTIVE"), Some(12.5), Some(false))
    );
    assert_eq!(p["price"], 12000, "Rupiah bulat, bukan float");
    let stock: String = sqlx::query_scalar("SELECT stock::text FROM products WHERE store_id = $1")
        .bind(f.store)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock, "12.500");
    let (st, v) = call(&f.r, "GET", "/seller/products", &f.s.token, None).await;
    assert_eq!(
        (st, v["data"].as_array().map(Vec::len)),
        (StatusCode::OK, Some(1))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn n01_n02_n03_e04_validasi_tidak_menyimpan(pool: PgPool) {
    let f = fx(&pool).await;
    for price in [50, 60_000_000] {
        let mut b = body(&pool, &f).await;
        b["price"] = json!(price);
        let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
        );
        assert_eq!(msg(&v), "Harga harus antara Rp 100 dan Rp 50.000.000.");
    }
    let mut b = body(&pool, &f).await;
    b["stock"] = json!(-1);
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(
        (st, msg(&v)),
        (StatusCode::BAD_REQUEST, "Stok tidak boleh negatif.")
    );
    // Foto belum lolos pemeriksaan (magic-bytes/ukuran) atau milik orang lain.
    let mut b = body(&pool, &f).await;
    b["media_ids"] = json!([photo(&pool, f.s.id, false).await]);
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(
        (st, msg(&v)),
        (
            StatusCode::BAD_REQUEST,
            "Foto harus jpg, png, atau webp maksimal 5 MB."
        )
    );
    let other = seller(&f.r, &pool).await;
    let mut b = body(&pool, &f).await;
    b["media_ids"] = json!([photo(&pool, other.id, true).await]);
    let (st, _) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // Foto keenam.
    let mut b = body(&pool, &f).await;
    let mut ids = vec![];
    for _ in 0..6 {
        ids.push(photo(&pool, f.s.id, true).await);
    }
    b["media_ids"] = json!(ids);
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!((st, msg(&v)), (StatusCode::BAD_REQUEST, "Maksimal 5 foto."));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "tidak ada produk tersimpan");
}

#[sqlx::test(migrations = "../../migrations")]
async fn n04_toko_pending_produk_inactive_dan_409(pool: PgPool) {
    let r = rig(&pool);
    let s = seller(&r, &pool).await;
    let st = store(&pool, s.id, "PENDING_REVIEW").await;
    let cat = category(&pool, None, false).await;
    let f = Fx {
        r,
        s,
        store: st,
        cat,
    };
    let b = body(&pool, &f).await;
    let (status, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(
        (status, code(&v)),
        (StatusCode::CONFLICT, "STORE_NOT_ACTIVE")
    );
    assert_eq!(
        msg(&v),
        "Toko belum disetujui. Produk belum bisa dipublikasikan."
    );
    let s: String = sqlx::query_scalar("SELECT status::text FROM products WHERE store_id = $1")
        .bind(f.store)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(s, "INACTIVE");
}

#[sqlx::test(migrations = "../../migrations")]
async fn n05_c07_kategori_terlarang_dan_kata_terlarang(pool: PgPool) {
    let f = fx(&pool).await;
    let bad = category(&pool, None, true).await;
    let mut b = body(&pool, &f).await;
    b["category_id"] = json!(bad);
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UNPROCESSABLE_ENTITY, "PROHIBITED_CATEGORY")
    );
    assert_eq!(msg(&v), "Kategori ini tidak diperbolehkan.");

    sqlx::query("UPDATE system_settings SET value = '[\"kataterlarang\"]' WHERE key = 'prohibited_keywords'").execute(&pool).await.unwrap();
    let mut b = body(&pool, &f).await;
    b["name"] = json!("Jual KataTerlarang murah");
    let (st, v) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["message"], "Produk menunggu moderasi.");
    assert_eq!(v["data"]["product"]["moderation_flag"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn c03_c04_stok_inline_delta_dan_status_massal(pool: PgPool) {
    let f = fx(&pool).await;
    let id = make(&pool, &f).await;
    let path = format!("/seller/products/{id}/stock");
    let (st, v) = call(&f.r, "PATCH", &path, &f.s.token, Some(json!({"stock": 20}))).await;
    assert_eq!(
        (st, v["data"]["stock"].as_f64()),
        (StatusCode::OK, Some(20.0))
    );
    let (_, v) = call(
        &f.r,
        "PATCH",
        &path,
        &f.s.token,
        Some(json!({"delta": -5.5})),
    )
    .await;
    assert_eq!(v["data"]["stock"].as_f64(), Some(14.5));
    let (st, v) = call(
        &f.r,
        "PATCH",
        &path,
        &f.s.token,
        Some(json!({"delta": -100})),
    )
    .await;
    assert_eq!(
        (st, msg(&v)),
        (StatusCode::BAD_REQUEST, "Stok tidak boleh negatif.")
    );
    let (st, _) = call(
        &f.r,
        "PATCH",
        &path,
        &f.s.token,
        Some(json!({"stock": 1, "delta": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "tepat satu dari stock/delta");
    let s: f64 = sqlx::query_scalar("SELECT stock::float8 FROM products WHERE id = $1::uuid")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(s, 14.5, "stok tidak berubah pada penolakan");

    let (a, b) = (make(&pool, &f).await, make(&pool, &f).await);
    let (st, v) = call(
        &f.r,
        "PATCH",
        "/seller/products/status",
        &f.s.token,
        Some(json!({"ids": [id, a, b], "status": "INACTIVE"})),
    )
    .await;
    assert_eq!(
        (st, v["data"]["updated"].as_i64()),
        (StatusCode::OK, Some(3))
    );
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM products WHERE store_id=$1 AND status='INACTIVE'")
            .bind(f.store)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n, 3);
    // id asing dalam daftar massal: seluruh permintaan 404, tidak ada perubahan.
    let (st, _) = call(
        &f.r,
        "PATCH",
        "/seller/products/status",
        &f.s.token,
        Some(json!({"ids": [id, Uuid::new_v4()], "status": "ACTIVE"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM products WHERE store_id=$1 AND status='ACTIVE'")
            .bind(f.store)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn e03_habis_hanya_untuk_produk_dengan_stok_dilacak(pool: PgPool) {
    let f = fx(&pool).await;
    let mut tracked = body(&pool, &f).await;
    tracked["stock"] = json!(0);
    let mut free = body(&pool, &f).await;
    free["stock"] = json!(0);
    free["track_stock"] = json!(false);
    let (_, a) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(tracked)).await;
    let (_, b) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(free)).await;
    assert_eq!(a["data"]["product"]["sold_out"], true);
    assert_eq!(b["data"]["product"]["sold_out"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn c08_hapus_soft_delete_snapshot_pesanan_utuh(pool: PgPool) {
    let f = fx(&pool).await;
    let id = make(&pool, &f).await;
    let (st, _) = call(
        &f.r,
        "DELETE",
        &format!("/seller/products/{id}"),
        &f.s.token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, v) = call(&f.r, "GET", "/seller/products", &f.s.token, None).await;
    assert_eq!(v["data"].as_array().map(Vec::len), Some(0));
    let (st, _) = call(
        &f.r,
        "GET",
        &format!("/seller/products/{id}"),
        &f.s.token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let del: bool =
        sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM products WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(del, "baris tetap ada (soft delete)");
}

#[sqlx::test(migrations = "../../migrations")]
async fn m01_m02_m04_peran_idor_dan_field_asing(pool: PgPool) {
    let f = fx(&pool).await;
    let id = make(&pool, &f).await;
    let buyer = actor(&f.r, &pool, "BUYER", Audience::Buyer, "com.daridanke.buyer").await;
    let b = body(&pool, &f).await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/seller/products")
        .header("authorization", format!("Bearer {}", buyer.token))
        .header("x-app-id", "com.daridanke.buyer")
        .header("x-app-version", "1.0.0")
        .header("content-type", "application/json")
        .body(Body::from(b.to_string()))
        .unwrap();
    let (st, v) = send(&f.r, req).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));

    let other = seller(&f.r, &pool).await;
    store(&pool, other.id, "ACTIVE").await;
    let b = body(&pool, &f).await;
    let (st, v) = call(
        &f.r,
        "PUT",
        &format!("/seller/products/{id}"),
        &other.token,
        Some(b),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"));
    let (st, _) = call(
        &f.r,
        "DELETE",
        &format!("/seller/products/{id}"),
        &other.token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &f.r,
        "PATCH",
        &format!("/seller/products/{id}/stock"),
        &other.token,
        Some(json!({"stock": 1})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let mut b = body(&pool, &f).await;
    b["store_id"] = json!(Uuid::new_v4());
    let (st, _) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let mut b = body(&pool, &f).await;
    b["moderation_flag"] = json!(false);
    let (st, _) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn e02_ubah_harga_tidak_mengubah_snapshot_pesanan(pool: PgPool) {
    // Snapshot harga ada di `order_items.unit_price`; produk hanya menyimpan harga terkini.
    let f = fx(&pool).await;
    let id = make(&pool, &f).await;
    let cols: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'order_items'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        cols.contains(&"unit_price".to_owned()) && cols.contains(&"product_name".to_owned()),
        "{cols:?}"
    );
    let mut b = body(&pool, &f).await;
    b["price"] = json!(15000);
    let (st, _) = call(
        &f.r,
        "PUT",
        &format!("/seller/products/{id}"),
        &f.s.token,
        Some(b),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn kategori_c05_c06_n06_n07_m03(pool: PgPool) {
    let f = fx(&pool).await;
    let ops = admin(&f.r, &pool, "OPS_ADMIN").await;
    let viewer = admin(&f.r, &pool, "SUPPORT_VIEWER").await;
    let (st, v) = acall(
        &f.r,
        "POST",
        "/admin/categories",
        &ops,
        Some(json!({"name": "Beras"})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let parent: Uuid = v["data"]["id"].as_str().unwrap().parse().unwrap();
    let (st, v) = acall(
        &f.r,
        "POST",
        "/admin/categories",
        &ops,
        Some(json!({"name": "Beras Merah", "parent_id": parent})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let child: Uuid = v["data"]["id"].as_str().unwrap().parse().unwrap();
    // N07: tingkat ketiga
    let (st, v) = acall(
        &f.r,
        "POST",
        "/admin/categories",
        &ops,
        Some(json!({"name": "Level Tiga", "parent_id": child})),
    )
    .await;
    assert_eq!(
        (st, msg(&v)),
        (StatusCode::BAD_REQUEST, "Kategori maksimal 2 level.")
    );
    // M03: peran hanya-lihat
    let (st, v) = acall(
        &f.r,
        "POST",
        "/admin/categories",
        &viewer,
        Some(json!({"name": "Tak Boleh"})),
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"));
    let (st, _) = call(
        &f.r,
        "POST",
        "/admin/categories",
        &f.s.token,
        Some(json!({"name": "Penjual"})),
    )
    .await;
    assert!(st == StatusCode::FORBIDDEN || st == StatusCode::UNAUTHORIZED);
    // N06: kategori berisi produk
    let mut b = body(&pool, &f).await;
    b["category_id"] = json!(child);
    let (st, _) = call(&f.r, "POST", "/seller/products", &f.s.token, Some(b)).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, v) = acall(
        &f.r,
        "DELETE",
        &format!("/admin/categories/{child}"),
        &ops,
        None,
    )
    .await;
    assert_eq!((st, code(&v)), (StatusCode::CONFLICT, "CATEGORY_NOT_EMPTY"));
    assert_eq!(msg(&v), "Kategori berisi produk. Nonaktifkan saja.");
    // C06: nonaktif tidak ada di pohon publik
    let (st, _) = acall(
        &f.r,
        "PUT",
        &format!("/admin/categories/{child}"),
        &ops,
        Some(json!({"name": "Beras Merah", "parent_id": parent, "is_active": false})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let req = Request::builder()
        .uri("/api/v1/public/categories")
        .body(Body::empty())
        .unwrap();
    let (st, v) = send(&f.r, req).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        !v.to_string().contains(&child.to_string()),
        "kategori nonaktif tidak tampil"
    );
    assert!(v.to_string().contains(&parent.to_string()));
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM admin_audit_logs WHERE target_type = 'CATEGORY'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n, 3, "create x2 + update, penolakan tidak diaudit");
}

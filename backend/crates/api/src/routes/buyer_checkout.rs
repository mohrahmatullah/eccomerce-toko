//! cart-checkout-cod: `POST /buyer/checkout/quote` dan `POST /buyer/orders` (BUY-CHK-01..03, T1, G3, §6.5).
//! Harga, ongkir, total, radius, dan stok selalu dihitung ulang server dari DB; klien tidak menentukan angka.
//! Urutan validasi order: auth+audience -> integritas GPS -> idempotensi -> akun/COD -> rate limit ->
//! batas order -> quote valid (`GETDEL`) -> guard T1 -> transaksi (order, item, riwayat, job, outbox, keranjang).

use super::buyer_cart::{bad, check_address, load_cart, parse, uid, AddressBody};
use super::buyer_discover::{buyer, setting, slots_of, tiers_of};
use super::location::run_check_hashed;
use super::ok;
use super::seller_store::db_err;
use crate::error::{AppError, ErrorKind};
use crate::extract::{sanitize_text, AuthBuyer, IdempotencyKey};
use crate::idempotency;
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use cache::rate_limit::{policies, Decision};
use chrono::{DateTime, Duration, Utc};
use domain::clock::{Clock, OffsetClock};
use domain::cod_limit::{blocked, exceeds, limit_for, Tier};
use domain::fee::compute_delivery_fee;
use domain::geo::round_up_10m;
use domain::pricing::{line_total, parse_qty_milli, subtotal, total};
use domain::store_hours::effective_open;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_ATTEMPTS_CODE: usize = 5;
const QUOTE_TTL_SEC: i64 = 300;

fn now(state: &AppState) -> DateTime<Utc> {
    if state.config.notify.e2e_test_hooks {
        OffsetClock.now()
    } else {
        Utc::now()
    }
}

fn rupiah(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

// ------------------------------------------------------------------ quote

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct QuoteBody {
    pub address_id: Option<Uuid>,
    pub address_input: Option<AddressBody>,
    /// Fix GPS (`lat,lng,accuracy_m,captured_at,is_mock`), diperiksa gps-integrity.
    pub gps: Value,
    pub confirm_pin: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QLine {
    product_id: Uuid,
    name: String,
    unit: String,
    unit_price: i64,
    qty_milli: i64,
    note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QAddr {
    recipient_name: String,
    recipient_phone: String,
    address_text: String,
    landmark: Option<String>,
    lat: f64,
    lng: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredQuote {
    buyer_id: Uuid,
    store_id: Uuid,
    lines: Vec<QLine>,
    addr: QAddr,
    gps: (f64, f64),
    expires_at: DateTime<Utc>,
}

struct Eval {
    store_name: String,
    est_prep: i32,
    lines: Vec<QLine>,
    subtotal: i64,
    fee: i64,
    total: i64,
    d_addr: i64,
    radius_m: i64,
    mismatch: bool,
    reasons: Vec<&'static str>,
    cod_limit: i64,
    cod_blocked_until: Option<DateTime<Utc>>,
}

const EARLY: [&str; 3] = ["STORE_CLOSED", "ITEM_UNAVAILABLE", "INSUFFICIENT_STOCK"];

/// Hitung ulang semuanya dari DB untuk `lines` (qty dari keranjang/quote) pada harga dan stok saat ini.
async fn evaluate(
    state: &AppState,
    user: Uuid,
    store_id: Uuid,
    lines: &[QLine],
    addr: (f64, f64),
    gps: (f64, f64),
) -> Result<Eval, AppError> {
    let s = sqlx::query(
        "SELECT s.name, s.status::text AS status, s.timezone, s.is_open_manual, s.closed_until, s.fee_mode::text AS fee_mode, \
                s.fee_flat, s.fee_tiers, s.min_order_amount, s.delivery_radius_m, s.est_prep_minutes, \
                ST_Distance(s.location, ST_SetSRID(ST_MakePoint($2,$3),4326)::geography) AS d_addr, \
                ST_Distance(s.location, ST_SetSRID(ST_MakePoint($4,$5),4326)::geography) AS d_gps, \
                ST_Distance(ST_SetSRID(ST_MakePoint($2,$3),4326)::geography, ST_SetSRID(ST_MakePoint($4,$5),4326)::geography) AS d_mis \
         FROM stores s WHERE s.id = $1",
    )
    .bind(store_id)
    .bind(addr.1)
    .bind(addr.0)
    .bind(gps.1)
    .bind(gps.0)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?
    .ok_or_else(AppError::not_found)?;

    let ids: Vec<Uuid> = lines.iter().map(|l| l.product_id).collect();
    let prods = sqlx::query(
        "SELECT p.id, p.name, p.unit::text AS unit, p.price, p.track_stock, p.stock::text AS stock, \
                (p.status = 'ACTIVE' AND p.deleted_at IS NULL AND p.store_id = $2) AS available \
         FROM products p WHERE p.id = ANY($1)",
    )
    .bind(&ids)
    .bind(store_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db_err)?;

    let mut out = Vec::new();
    let (mut unavailable, mut short) = (false, false);
    for l in lines {
        match prods
            .iter()
            .find(|p| p.get::<Uuid, _>("id") == l.product_id)
        {
            Some(p) => {
                if !p.get::<bool, _>("available") {
                    unavailable = true;
                }
                let stock = parse_qty_milli(&p.get::<String, _>("stock")).unwrap_or(0);
                if p.get::<bool, _>("track_stock") && stock < l.qty_milli {
                    short = true;
                }
                out.push(QLine {
                    product_id: l.product_id,
                    name: p.get("name"),
                    unit: p.get("unit"),
                    unit_price: p.get("price"),
                    qty_milli: l.qty_milli,
                    note: l.note.clone(),
                });
            }
            None => {
                unavailable = true;
                out.push(l.clone());
            }
        }
    }

    let prof = sqlx::query(
        "SELECT bp.trust::text AS trust, bp.cod_blocked_until FROM users u LEFT JOIN buyer_profiles bp ON bp.user_id = u.id WHERE u.id = $1",
    )
    .bind(user)
    .fetch_optional(&state.pool)
    .await
    .map_err(db_err)?;
    let tier = Tier::parse(
        &prof
            .as_ref()
            .and_then(|r| r.get::<Option<String>, _>("trust"))
            .unwrap_or_default(),
    );
    let cod_until = prof
        .as_ref()
        .and_then(|r| r.get::<Option<DateTime<Utc>>, _>("cod_blocked_until"));
    let int = |v: Value, d: i64| v.as_i64().unwrap_or(d);
    let cod_limit = limit_for(
        tier,
        int(setting(state, "cod_max_amount_new_buyer").await?, 150_000),
        int(setting(state, "cod_max_amount_regular").await?, 500_000),
        int(setting(state, "cod_max_amount_trusted").await?, 1_000_000),
    );
    let gmin = int(setting(state, "radius_global_min_m").await?, 200);
    let gmax = int(setting(state, "radius_global_max_m").await?, 10_000);
    let mis_m = int(setting(state, "address_gps_mismatch_m").await?, 500);

    let delivery_radius: i64 = i64::from(s.get::<i32, _>("delivery_radius_m"));
    let radius_m = domain::eligibility::effective_radius_m(delivery_radius, gmax);
    let d_addr = round_up_10m(s.get::<f64, _>("d_addr"));
    let d_gps = round_up_10m(s.get::<f64, _>("d_gps"));
    let at = now(state);
    let slots = slots_of(state, store_id).await?;
    let open = s.get::<String, _>("status") == "ACTIVE"
        && effective_open(
            s.get("is_open_manual"),
            s.get::<Option<DateTime<Utc>>, _>("closed_until"),
            &slots,
            &s.get::<String, _>("timezone"),
            at,
        );
    let fee = compute_delivery_fee(
        &s.get::<String, _>("fee_mode"),
        s.get("fee_flat"),
        &tiers_of(s.get("fee_tiers")),
        d_addr,
    );
    let sub = subtotal(
        &out.iter()
            .map(|l| line_total(l.unit_price, l.qty_milli))
            .collect::<Vec<_>>(),
    );
    let tot = total(sub, fee);

    let mut reasons = Vec::new();
    if blocked(cod_until, at) {
        reasons.push("COD_BLOCKED");
    }
    if !open {
        reasons.push("STORE_CLOSED");
    }
    if unavailable {
        reasons.push("ITEM_UNAVAILABLE");
    }
    if short {
        reasons.push("INSUFFICIENT_STOCK");
    }
    if delivery_radius < gmin || d_addr > radius_m || d_gps > radius_m {
        reasons.push("OUT_OF_RADIUS");
    }
    if sub < s.get::<i64, _>("min_order_amount") {
        reasons.push("BELOW_MIN_ORDER");
    }
    if exceeds(tot, cod_limit) {
        reasons.push("COD_LIMIT_EXCEEDED");
    }
    Ok(Eval {
        store_name: s.get("name"),
        est_prep: s.get("est_prep_minutes"),
        lines: out,
        subtotal: sub,
        fee,
        total: tot,
        d_addr,
        radius_m,
        mismatch: s.get::<f64, _>("d_mis") > mis_m as f64,
        reasons,
        cod_limit,
        cod_blocked_until: cod_until.filter(|u| blocked(Some(*u), at)),
    })
}

fn reject(reason: &str, e: &Eval) -> AppError {
    let kind = match reason {
        "COD_BLOCKED" => ErrorKind::COD_BLOCKED,
        "STORE_CLOSED" => ErrorKind::STORE_CLOSED,
        "ITEM_UNAVAILABLE" => ErrorKind::ITEM_UNAVAILABLE,
        "INSUFFICIENT_STOCK" => ErrorKind::INSUFFICIENT_STOCK,
        "OUT_OF_RADIUS" => ErrorKind::OUT_OF_RADIUS,
        "BELOW_MIN_ORDER" => ErrorKind::BELOW_MIN_ORDER,
        _ => {
            return AppError::new(ErrorKind::COD_LIMIT_EXCEEDED).with_message(format!(
                "Total melebihi batas COD akun Anda (Rp {}).",
                rupiah(e.cod_limit)
            ))
        }
    };
    AppError::new(kind)
}

async fn save_quote(state: &AppState, q: &StoredQuote) -> Result<Uuid, AppError> {
    let redis = state
        .redis
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let id = Uuid::new_v4();
    redis
        .set(
            &cache::keys::quote(&id.to_string()),
            &serde_json::to_string(q).map_err(AppError::internal)?,
        )
        .await
        .map_err(|_| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    Ok(id)
}

fn gps_point(gps: &Value) -> Result<(f64, f64), AppError> {
    match (
        gps.get("lat").and_then(Value::as_f64),
        gps.get("lng").and_then(Value::as_f64),
    ) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(bad("Data lokasi tidak valid.", "gps", "INVALID")),
    }
}

/// Perangkat atau IP ada di blacklist: `403 ACCOUNT_BLACKLISTED` (cache `dev:blocked:{fp}`).
async fn origin_guard(state: &AppState, meta: &crate::extract::ClientMeta) -> Result<(), AppError> {
    if let Some(d) = meta.device_id() {
        let blocked = state
            .auth
            .origin_blocked(d, &meta.ip)
            .await
            .map_err(|e| AppError::internal(format!("{e:?}")))?;
        if blocked {
            return Err(
                AppError::new(ErrorKind::ACCOUNT_BLACKLISTED).with_message("Akun diblokir.")
            );
        }
    }
    Ok(())
}

/// Akun harus ACTIVE; status lain ditolak dengan kode spesifik.
async fn account_guard(state: &AppState, user: Uuid) -> Result<(), AppError> {
    let st: Option<String> = sqlx::query_scalar("SELECT status::text FROM users WHERE id = $1")
        .bind(user)
        .fetch_optional(&state.pool)
        .await
        .map_err(db_err)?;
    match st.as_deref() {
        Some("SUSPENDED") => Err(AppError::new(ErrorKind::ACCOUNT_SUSPENDED)),
        Some("BLACKLISTED") => Err(AppError::new(ErrorKind::ACCOUNT_BLACKLISTED)),
        Some(_) => Ok(()),
        None => Err(AppError::not_found()),
    }
}

#[utoipa::path(post, path = "/api/v1/buyer/checkout/quote", tag = "cart-checkout-cod", request_body = QuoteBody,
    params(("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 200, description = "Quote 300 detik, sekali pakai; eligibility dengan alasan"),
              (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
              (status = 403, description = "FORBIDDEN_ROLE, ACCOUNT_*, MOCK_LOCATION_DETECTED, INTEGRITY_FAILED", body = dto::ApiError),
              (status = 404, description = "NOT_FOUND (alamat milik orang lain)", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn quote(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    headers: HeaderMap,
    meta: crate::extract::ClientMeta,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let a = buyer(auth)?;
    let user = uid(&a);
    origin_guard(&state, &meta).await?;
    let b: QuoteBody = parse(&body)?;
    let fix = serde_json::to_vec(&b.gps).map_err(AppError::internal)?;
    run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    let gps = gps_point(&b.gps)?;
    account_guard(&state, user).await?;

    let addr = match (b.address_id, b.address_input) {
        (Some(id), None) => {
            let r = sqlx::query(
                "SELECT recipient_name, recipient_phone, address_text, landmark, ST_Y(location::geometry) AS lat, ST_X(location::geometry) AS lng \
                 FROM buyer_addresses WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL",
            )
            .bind(id)
            .bind(user)
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?
            .ok_or_else(AppError::not_found)?;
            QAddr {
                recipient_name: r.get("recipient_name"),
                recipient_phone: r.get("recipient_phone"),
                address_text: r.get("address_text"),
                landmark: r.get("landmark"),
                lat: r.get("lat"),
                lng: r.get("lng"),
            }
        }
        (None, Some(mut inp)) => {
            check_address(&mut inp)?;
            QAddr {
                recipient_name: inp.recipient_name,
                recipient_phone: inp.recipient_phone,
                address_text: inp.address_text,
                landmark: inp.landmark,
                lat: inp.lat,
                lng: inp.lng,
            }
        }
        _ => {
            return Err(bad(
                "Pilih alamat antar.",
                "address_id",
                "EXACTLY_ONE_OF_ADDRESS",
            ))
        }
    };

    let Some((store_id, _, cart)) = load_cart(&state, user).await? else {
        return Err(bad("Keranjang kosong.", "cart", "EMPTY"));
    };
    let max_lines = setting(&state, "order_max_lines")
        .await?
        .as_i64()
        .unwrap_or(30);
    if cart.len() as i64 > max_lines {
        return Err(bad(
            "Maksimal 30 jenis produk per pesanan.",
            "items",
            "MAX_LINES",
        ));
    }
    let lines: Vec<QLine> = cart
        .iter()
        .map(|l| QLine {
            product_id: l.product_id,
            name: l.name.clone(),
            unit: l.unit.clone(),
            unit_price: l.unit_price,
            qty_milli: l.qty_milli,
            note: l.note.clone(),
        })
        .collect();
    let ev = evaluate(&state, user, store_id, &lines, (addr.lat, addr.lng), gps).await?;
    let expires_at = now(&state) + Duration::seconds(QUOTE_TTL_SEC);
    let qid = save_quote(
        &state,
        &StoredQuote {
            buyer_id: user,
            store_id,
            lines: ev.lines.clone(),
            addr,
            gps,
            expires_at,
        },
    )
    .await?;
    Ok(ok(json!({
        "quote_id": qid, "expires_at": expires_at,
        "store": { "id": store_id, "name": ev.store_name },
        "items": ev.lines.iter().map(|l| json!({
            "product_id": l.product_id, "name": l.name, "unit": l.unit, "unit_price": l.unit_price,
            "qty": l.qty_milli as f64 / 1000.0, "line_total": line_total(l.unit_price, l.qty_milli),
        })).collect::<Vec<_>>(),
        "subtotal": ev.subtotal, "delivery_fee": ev.fee, "total_amount": ev.total,
        "distance_m": ev.d_addr, "estimate_minutes": ev.est_prep, "cod_limit": ev.cod_limit,
        "address_gps_mismatch": ev.mismatch,
        "cod_hint": format!("Siapkan uang pas Rp {}", rupiah(ev.total)),
        "eligibility": { "eligible": ev.reasons.is_empty(), "reasons": ev.reasons, "cod_blocked_until": ev.cod_blocked_until },
    })))
}

// ------------------------------------------------------------------ order

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OrderBody {
    pub quote_id: Uuid,
    pub buyer_note: Option<String>,
    pub gps: Value,
    pub confirm_pin: Option<bool>,
    pub payment_method: Option<String>,
}

#[derive(Serialize)]
struct IdemPayload {
    quote_id: Uuid,
    buyer_note: Option<String>,
    confirm_pin: bool,
}

async fn limits(state: &AppState, user: Uuid) -> Result<(), AppError> {
    let max_active = setting(state, "max_active_orders_per_buyer")
        .await?
        .as_i64()
        .unwrap_or(3);
    let max_day = setting(state, "max_orders_per_buyer_per_day")
        .await?
        .as_i64()
        .unwrap_or(10);
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM orders WHERE buyer_id = $1 \
         AND status IN ('PENDING_SELLER','ACCEPTED','PREPARING','OUT_FOR_DELIVERY')",
    )
    .bind(user)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if active >= max_active {
        return Err(AppError::new(ErrorKind::ORDER_LIMIT)
            .with_message("Batas pesanan aktif tercapai.")
            .retry_after(300));
    }
    let (today, secs): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE created_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') AT TIME ZONE 'Asia/Jakarta')), \
                EXTRACT(EPOCH FROM ((date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') + interval '1 day') AT TIME ZONE 'Asia/Jakarta' - now()))::bigint \
         FROM orders WHERE buyer_id = $1",
    )
    .bind(user)
    .fetch_one(&state.pool)
    .await
    .map_err(db_err)?;
    if today >= max_day {
        return Err(AppError::new(ErrorKind::ORDER_LIMIT)
            .with_message("Batas pesanan harian tercapai.")
            .retry_after(secs.max(1) as u64));
    }
    Ok(())
}

#[utoipa::path(post, path = "/api/v1/buyer/orders", tag = "cart-checkout-cod", request_body = OrderBody,
    params(("Idempotency-Key" = String, Header, description = "UUID wajib"),
           ("X-Integrity-Token" = Option<String>, Header, description = "Token Play Integrity (dev: STUB-OK)")),
    responses((status = 201, description = "Pesanan dibuat PENDING_SELLER"),
              (status = 200, description = "Replay kunci sama (Idempotent-Replay: true)"),
              (status = 400, description = "VALIDATION_ERROR", body = dto::ApiError),
              (status = 403, description = "FORBIDDEN_ROLE, ACCOUNT_*, COD_BLOCKED, MOCK_LOCATION_DETECTED", body = dto::ApiError),
              (status = 409, description = "PRICE_CHANGED (+ quote baru), STORE_CLOSED, INSUFFICIENT_STOCK, ITEM_UNAVAILABLE", body = dto::ApiError),
              (status = 410, description = "QUOTE_EXPIRED", body = dto::ApiError),
              (status = 422, description = "OUT_OF_RADIUS, BELOW_MIN_ORDER, COD_LIMIT_EXCEEDED, IDEMPOTENCY_KEY_REUSED, ADDRESS_CONFIRMATION_REQUIRED", body = dto::ApiError),
              (status = 429, description = "ORDER_LIMIT, RATE_LIMITED", body = dto::ApiError)),
    security(("bearer" = [])))]
pub async fn create_order(
    State(state): State<AppState>,
    auth: Result<AuthBuyer, AppError>,
    key: Result<IdempotencyKey, AppError>,
    headers: HeaderMap,
    meta: crate::extract::ClientMeta,
    body: Bytes,
) -> Result<Response, AppError> {
    let a = buyer(auth)?;
    let user = uid(&a);
    origin_guard(&state, &meta).await?;
    let IdempotencyKey(key) = key.map_err(|e| {
        let missing = e.details.iter().any(|d| d.issue == "REQUIRED");
        e.with_message(if missing {
            "Idempotency-Key wajib diisi."
        } else {
            "Idempotency-Key tidak valid."
        })
    })?;
    let b: OrderBody = parse(&body)?;
    if b.payment_method.as_deref().is_some_and(|m| m != "COD") {
        return Err(bad("Hanya pembayaran COD.", "payment_method", "ONLY_COD"));
    }
    let note = b
        .buyer_note
        .as_deref()
        .map(sanitize_text)
        .filter(|n| !n.is_empty());
    if note.as_ref().is_some_and(|n| n.chars().count() > 200) {
        return Err(bad(
            "Catatan maksimal 200 karakter.",
            "buyer_note",
            "MAX_200",
        ));
    }
    let fix = serde_json::to_vec(&b.gps).map_err(AppError::internal)?;
    run_check_hashed(&state, &a.0, &headers, &fix, &body).await?;
    let gps = gps_point(&b.gps)?;
    let confirm = b.confirm_pin == Some(true);
    let payload = IdemPayload {
        quote_id: b.quote_id,
        buyer_note: note.clone(),
        confirm_pin: confirm,
    };
    let st = state.clone();
    let quote_id = b.quote_id;
    idempotency::run(
        &state.pool,
        user,
        "POST /buyer/orders",
        key,
        &payload,
        move || place(st, user, key, quote_id, note, gps, confirm),
    )
    .await
}

async fn place(
    state: AppState,
    user: Uuid,
    key: Uuid,
    quote_id: Uuid,
    note: Option<String>,
    gps: (f64, f64),
    confirm: bool,
) -> Result<(StatusCode, Value), AppError> {
    account_guard(&state, user).await?;
    let cod_until: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT cod_blocked_until FROM buyer_profiles WHERE user_id = $1")
            .bind(user)
            .fetch_optional(&state.pool)
            .await
            .map_err(db_err)?
            .flatten();
    if let (true, Some(u)) = (blocked(cod_until, now(&state)), cod_until) {
        return Err(AppError::new(ErrorKind::COD_BLOCKED).with_message(format!(
            "COD Anda diblokir sampai {}.",
            super::auth_common::id_date(u)
        )));
    }
    if let Decision::Limited { retry_after_secs } = state
        .limiter
        .check(&policies::ORDER_CREATE_MINUTE, &user.to_string())
        .await
        .decision
    {
        state
            .metrics
            .rate_limited
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return Err(AppError::new(ErrorKind::RATE_LIMITED).retry_after(retry_after_secs));
    }
    limits(&state, user).await?;

    let redis = state
        .redis
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let raw = redis
        .getdel(&cache::keys::quote(&quote_id.to_string()))
        .await
        .map_err(|_| AppError::new(ErrorKind::SERVICE_UNAVAILABLE))?;
    let q: StoredQuote = raw
        .and_then(|r| serde_json::from_str(&r).ok())
        .filter(|q: &StoredQuote| q.buyer_id == user && q.expires_at > now(&state))
        .ok_or_else(|| AppError::new(ErrorKind::QUOTE_EXPIRED))?;

    let ev = evaluate(
        &state,
        user,
        q.store_id,
        &q.lines,
        (q.addr.lat, q.addr.lng),
        gps,
    )
    .await?;
    if let Some(r) = ev.reasons.iter().find(|r| EARLY.contains(r)) {
        return Err(reject(r, &ev));
    }
    let changed = ev.lines.iter().any(|l| {
        q.lines
            .iter()
            .find(|o| o.product_id == l.product_id)
            .is_none_or(|o| o.unit_price != l.unit_price)
    });
    if changed {
        let id = save_quote(
            &state,
            &StoredQuote {
                buyer_id: user,
                store_id: q.store_id,
                lines: ev.lines.clone(),
                addr: q.addr.clone(),
                gps,
                expires_at: now(&state) + Duration::seconds(QUOTE_TTL_SEC),
            },
        )
        .await?;
        return Err(
            AppError::new(ErrorKind::PRICE_CHANGED).with_detail("quote_id", &id.to_string())
        );
    }
    if let Some(r) = ev.reasons.first() {
        return Err(reject(r, &ev));
    }
    if ev.mismatch && !confirm {
        return Err(AppError::new(ErrorKind::ADDRESS_CONFIRMATION_REQUIRED));
    }

    let timeout = setting(&state, "seller_response_timeout_sec")
        .await?
        .as_i64()
        .unwrap_or(600);
    let at = now(&state);
    let expires_at = at + Duration::seconds(timeout);
    let order_id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(db_err)?;
    let (mut code, mut short) = (String::new(), String::new());
    let mut inserted = false;
    for _ in 0..MAX_ATTEMPTS_CODE {
        let r = Uuid::new_v4();
        let rb = r.as_bytes();
        code = domain::order_code::order_code(at.date_naive(), [rb[0], rb[1]]);
        short = domain::order_code::short_code([rb[2], rb[3], rb[4], rb[5], rb[6]]);
        let n = sqlx::query(
            "INSERT INTO orders (id, order_code, short_code, buyer_id, store_id, subtotal_amount, delivery_fee, total_amount, \
                recipient_name, recipient_phone, address_text, landmark, delivery_point, buyer_gps_point, store_point_snapshot, \
                store_radius_snapshot_m, distance_m, buyer_note, idempotency_key, expires_at, address_gps_mismatch_confirmed) \
             SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12, ST_SetSRID(ST_MakePoint($13,$14),4326)::geography, \
                ST_SetSRID(ST_MakePoint($15,$16),4326)::geography, s.location, $17, $18, $19, $20, $21, $22 \
             FROM stores s WHERE s.id = $5 ON CONFLICT DO NOTHING",
        )
        .bind(order_id)
        .bind(&code)
        .bind(&short)
        .bind(user)
        .bind(q.store_id)
        .bind(ev.subtotal)
        .bind(ev.fee)
        .bind(ev.total)
        .bind(&q.addr.recipient_name)
        .bind(&q.addr.recipient_phone)
        .bind(&q.addr.address_text)
        .bind(&q.addr.landmark)
        .bind(q.addr.lng)
        .bind(q.addr.lat)
        .bind(gps.1)
        .bind(gps.0)
        .bind(ev.radius_m as i32)
        .bind(ev.d_addr as i32)
        .bind(&note)
        .bind(key)
        .bind(expires_at)
        .bind(ev.mismatch && confirm)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?
        .rows_affected();
        if n == 1 {
            inserted = true;
            break;
        }
    }
    if !inserted {
        return Err(AppError::internal("kode pesanan bentrok berulang"));
    }
    for l in &ev.lines {
        sqlx::query(
            "INSERT INTO order_items (id, order_id, product_id, product_name, unit, unit_price, qty, line_total, note) \
             VALUES ($1,$2,$3,$4,$5::unit_type,$6,$7::numeric,$8,$9)",
        )
        .bind(Uuid::new_v4())
        .bind(order_id)
        .bind(l.product_id)
        .bind(&l.name)
        .bind(&l.unit)
        .bind(l.unit_price)
        .bind(format!("{}.{:03}", l.qty_milli / 1000, l.qty_milli % 1000))
        .bind(line_total(l.unit_price, l.qty_milli))
        .bind(&l.note)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    sqlx::query(
        "INSERT INTO order_status_history (order_id, from_status, to_status, actor, actor_id, meta) \
         VALUES ($1, NULL, 'PENDING_SELLER', 'BUYER', $2, $3)",
    )
    .bind(order_id)
    .bind(user)
    .bind(json!({ "gps": { "lat": gps.0, "lng": gps.1 }, "address_gps_mismatch": ev.mismatch }))
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    worker::timers::schedule_seller_timers(&mut tx, order_id, at, timeout)
        .await
        .map_err(db_err)?;
    db::order_notify::order_created(&mut tx, order_id, &state.config.notify.app_url)
        .await
        .map_err(AppError::internal)?;
    sqlx::query(
        "DELETE FROM cart_items WHERE cart_id IN (SELECT id FROM carts WHERE buyer_id = $1) AND product_id = ANY($2)",
    )
    .bind(user)
    .bind(ev.lines.iter().map(|l| l.product_id).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "UPDATE carts SET store_id = CASE WHEN EXISTS (SELECT 1 FROM cart_items WHERE cart_id = carts.id) THEN store_id END, \
                updated_at = now() WHERE buyer_id = $1",
    )
    .bind(user)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;

    if ev.mismatch && confirm {
        let _ = db::gps_events::insert_event(
            &state.pool,
            user,
            None,
            "ADDRESS_MISMATCH",
            Some(gps),
            None,
            &json!({ "order_id": order_id, "confirmed": true }),
        )
        .await;
    }
    if let Some(r) = &state.redis {
        let msg =
            json!({ "order_id": order_id, "status": "PENDING_SELLER", "version": 1 }).to_string();
        let _ = r
            .publish(&cache::keys::ch_orders(&q.store_id.to_string()), &msg)
            .await;
        let _ = r.publish(&cache::keys::ch_orders("admin"), &msg).await;
    }
    Ok((
        StatusCode::CREATED,
        json!({
            "order_id": order_id, "order_code": code, "short_code": short, "status": "PENDING_SELLER",
            "expires_at": expires_at, "subtotal_amount": ev.subtotal, "delivery_fee": ev.fee, "total_amount": ev.total,
        }),
    ))
}

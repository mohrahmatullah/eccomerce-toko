//! Notifikasi order -> baris outbox (WhatsApp + FCM + Web Push). Dipanggil dalam transaksi order.
//! Tidak pernah memuat PIN, token, atau nomor pembeli (SYS-02); `outbox::enqueue` memindai semua parameter.

use crate::outbox::{enqueue, Channel, NewOutbox, OutboxError};
use chrono::{DateTime, Duration, Utc};
use domain::wa_template as t;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

struct OrderRow {
    code: String,
    short_code: String,
    status: String,
    version: i32,
    total: i64,
    distance_m: i32,
    expires_at: Option<DateTime<Utc>>,
    items: i64,
    seller_id: Uuid,
    seller_phone: String,
    buyer_id: Uuid,
}

async fn load(conn: &mut PgConnection, order_id: Uuid) -> Result<OrderRow, sqlx::Error> {
    type Raw = (
        String,
        String,
        String,
        i32,
        i64,
        i32,
        Option<DateTime<Utc>>,
        i64,
        Uuid,
        String,
        Uuid,
    );
    let r: Raw =
        sqlx::query_as(
            "SELECT o.order_code, o.short_code, o.status::text, o.version, o.total_amount, o.distance_m, \
                    o.expires_at, (SELECT count(*) FROM order_items i WHERE i.order_id = o.id), \
                    s.owner_id, u.phone_e164, o.buyer_id \
             FROM orders o JOIN stores s ON s.id = o.store_id JOIN users u ON u.id = s.owner_id \
             WHERE o.id = $1",
        )
        .bind(order_id)
        .fetch_one(conn)
        .await?;
    Ok(OrderRow {
        code: r.0,
        short_code: r.1,
        status: r.2,
        version: r.3,
        total: r.4,
        distance_m: r.5,
        expires_at: r.6,
        items: r.7,
        seller_id: r.8,
        seller_phone: r.9,
        buyer_id: r.10,
    })
}

fn link(app_url: &str, short_code: &str) -> String {
    format!("{}/o/{short_code}", app_url.trim_end_matches('/'))
}

/// `HH.MM` WIB (UTC+7) untuk batas respons di teks WA.
fn wib_clock(at: Option<DateTime<Utc>>) -> String {
    at.map_or_else(
        || "-".to_owned(),
        |t| (t + Duration::hours(7)).format("%H.%M").to_string(),
    )
}

async fn device_tokens(conn: &mut PgConnection, user_id: Uuid) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT fcm_token FROM devices WHERE user_id=$1 AND fcm_token IS NOT NULL AND NOT is_blocked ORDER BY last_seen_at DESC",
    )
    .bind(user_id)
    .fetch_all(conn)
    .await
}

async fn push_endpoints(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT endpoint FROM web_push_subscriptions WHERE user_id=$1 ORDER BY created_at",
    )
    .bind(user_id)
    .fetch_all(conn)
    .await
}

fn push_params(o: &OrderRow, order_id: Uuid) -> Value {
    json!({"order_id": order_id.to_string(), "status": o.status, "version": o.version})
}

/// Penjual: WA (template) + FCM per perangkat + Web Push per langganan, sebagai satu paket.
async fn to_seller(
    conn: &mut PgConnection,
    o: &OrderRow,
    order_id: Uuid,
    template: &str,
    wa_params: Value,
) -> Result<(), OutboxError> {
    let base = |channel, to_address: String, params| NewOutbox {
        channel,
        to_user_id: Some(o.seller_id),
        to_address,
        order_id: Some(order_id),
        template: template.to_owned(),
        params,
    };
    let wa_params_for_staff = wa_params.clone();
    enqueue(
        conn,
        &base(Channel::Whatsapp, o.seller_phone.clone(), wa_params),
    )
    .await?;
    // Staf yang diverifikasi OTP (SEL-STO-05) menerima WA yang sama; parameter tanpa data pembeli.
    let staff: Vec<String> = sqlx::query_scalar(
        "SELECT n.phone_e164 FROM store_notify_phones n JOIN stores s ON s.id = n.store_id \
         WHERE s.owner_id = $1 AND n.phone_e164 <> $2 ORDER BY n.verified_at, n.id",
    )
    .bind(o.seller_id)
    .bind(&o.seller_phone)
    .fetch_all(&mut *conn)
    .await?;
    for phone in staff {
        enqueue(
            conn,
            &base(Channel::Whatsapp, phone, wa_params_for_staff.clone()),
        )
        .await?;
    }
    for token in device_tokens(conn, o.seller_id).await? {
        enqueue(conn, &base(Channel::Fcm, token, push_params(o, order_id))).await?;
    }
    for ep in push_endpoints(conn, o.seller_id).await? {
        enqueue(conn, &base(Channel::WebPush, ep, push_params(o, order_id))).await?;
    }
    Ok(())
}

/// T1: pesanan baru ke penjual (`order_baru_penjual`).
pub async fn order_created(
    conn: &mut PgConnection,
    order_id: Uuid,
    app_url: &str,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let params = json!({
        "kode_pesanan": o.code,
        "jumlah_item": o.items.to_string(),
        "total_tunai": t::rupiah(o.total),
        "jarak_km": t::km(o.distance_m),
        "batas_respons": wib_clock(o.expires_at),
        "tautan": link(app_url, &o.short_code),
    });
    to_seller(conn, &o, order_id, "order_baru_penjual", params).await
}

/// Pengingat penjual (`pengingat_pesanan`), `minutes_left` dibulatkan ke atas.
pub async fn seller_reminder(
    conn: &mut PgConnection,
    order_id: Uuid,
    app_url: &str,
    now: DateTime<Utc>,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let left = o
        .expires_at
        .map_or(0, |e| ((e - now).num_seconds().max(0) + 59) / 60);
    let params = json!({
        "kode_pesanan": o.code,
        "sisa_menit": left.to_string(),
        "tautan": link(app_url, &o.short_code),
    });
    to_seller(conn, &o, order_id, "pengingat_pesanan", params).await
}

/// disputes-refunds: komplain baru ke penjual (`komplain_baru_penjual`).
pub async fn dispute_opened(
    conn: &mut PgConnection,
    order_id: Uuid,
    app_url: &str,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let params = json!({"kode_pesanan": o.code, "tautan": link(app_url, &o.short_code)});
    to_seller(conn, &o, order_id, "komplain_baru_penjual", params).await
}

/// disputes-refunds: kabar keputusan/refund ke penjual (`keputusan_sengketa`) dan ke pembeli.
pub async fn dispute_update(
    conn: &mut PgConnection,
    order_id: Uuid,
    text: &str,
    seller: bool,
    buyer: bool,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    if seller {
        let params = json!({"kode_pesanan": o.code, "keputusan": text});
        to_seller(conn, &o, order_id, "keputusan_sengketa", params).await?;
    }
    if buyer {
        buyer_status(conn, order_id, text).await?;
    }
    Ok(())
}

/// Pembatalan ke penjual (`pesanan_dibatalkan_penjual`) dan kabar ke pembeli.
pub async fn order_cancelled(
    conn: &mut PgConnection,
    order_id: Uuid,
    reason_text: &str,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let params = json!({"kode_pesanan": o.code, "alasan": reason_text});
    to_seller(conn, &o, order_id, "pesanan_dibatalkan_penjual", params).await?;
    buyer_status(conn, order_id, "dibatalkan").await
}

/// Hanya penjual: pembeli membatalkan sendiri (tanpa notifikasi balik ke pembeli).
pub async fn seller_cancelled(
    conn: &mut PgConnection,
    order_id: Uuid,
    reason_text: &str,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let params = json!({"kode_pesanan": o.code, "alasan": reason_text});
    to_seller(conn, &o, order_id, "pesanan_dibatalkan_penjual", params).await
}

/// Pembeli: FCM selalu (kanal utama); WA hanya bila `buyer_profiles.wa_notify = true` (E06).
pub async fn buyer_status(
    conn: &mut PgConnection,
    order_id: Uuid,
    status_text: &str,
) -> Result<(), OutboxError> {
    let o = load(conn, order_id).await?;
    let mk = |channel, to_address: String, params| NewOutbox {
        channel,
        to_user_id: Some(o.buyer_id),
        to_address,
        order_id: Some(order_id),
        template: "status_pesanan_pembeli".to_owned(),
        params,
    };
    for token in device_tokens(conn, o.buyer_id).await? {
        enqueue(conn, &mk(Channel::Fcm, token, push_params(&o, order_id))).await?;
    }
    let wa: Option<(bool, String)> = sqlx::query_as(
        "SELECT p.wa_notify, u.phone_e164 FROM buyer_profiles p JOIN users u ON u.id = p.user_id WHERE p.user_id = $1",
    )
    .bind(o.buyer_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((true, phone)) = wa {
        let params = json!({"kode_pesanan": o.code, "status_teks": status_text});
        enqueue(conn, &mk(Channel::Whatsapp, phone, params)).await?;
    }
    Ok(())
}

async fn variables(
    conn: &mut PgConnection,
    template: &str,
) -> Result<Option<(String, Vec<(String, String)>)>, sqlx::Error> {
    let row: Option<(String, Value)> =
        sqlx::query_as("SELECT body_preview, variables FROM wa_templates WHERE name = $1")
            .bind(template)
            .fetch_optional(conn)
            .await?;
    Ok(row.map(|(body, vars)| {
        let list = vars
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|v| {
                        (
                            v["name"].as_str().unwrap_or_default().to_owned(),
                            v["example"].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        (body, list)
    }))
}

/// Urutan nilai `{{1}}…` mengikuti urutan `variables` template; kunci hilang -> kosong.
pub fn ordered_values(names: &[String], params: &Value) -> Vec<String> {
    let empty = Map::new();
    let obj = params.as_object().unwrap_or(&empty);
    names
        .iter()
        .map(|n| {
            obj.get(n)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// Teks akhir yang dikirim WA untuk `template` + `params`; `None` bila template tidak ada.
pub async fn render(
    conn: &mut PgConnection,
    template: &str,
    params: &Value,
) -> Result<Option<String>, sqlx::Error> {
    let Some((body, vars)) = variables(conn, template).await? else {
        return Ok(None);
    };
    let names: Vec<String> = vars.into_iter().map(|(n, _)| n).collect();
    Ok(Some(t::render(&body, &ordered_values(&names, params))))
}

/// Pratinjau dengan contoh variabel (uji kirim admin dan pratinjau template).
pub async fn render_example(
    conn: &mut PgConnection,
    template: &str,
) -> Result<String, sqlx::Error> {
    let Some((body, vars)) = variables(conn, template).await? else {
        return Err(sqlx::Error::RowNotFound);
    };
    let examples: Vec<String> = vars.into_iter().map(|(_, e)| e).collect();
    Ok(t::render(&body, &examples))
}

/// fraud-reputation: peringatan ke penjual pada ambang strike (`peringatan_strike_penjual`), WA + FCM.
pub async fn strike_warning(
    conn: &mut PgConnection,
    seller_id: Uuid,
    strikes: i64,
) -> Result<(), OutboxError> {
    let phone: String = sqlx::query_scalar("SELECT phone_e164 FROM users WHERE id = $1")
        .bind(seller_id)
        .fetch_one(&mut *conn)
        .await?;
    let params = json!({"jumlah_strike": strikes.to_string()});
    let base = |channel, to_address: String| NewOutbox {
        channel,
        to_user_id: Some(seller_id),
        to_address,
        order_id: None,
        template: "peringatan_strike_penjual".to_owned(),
        params: params.clone(),
    };
    enqueue(conn, &base(Channel::Whatsapp, phone)).await?;
    for token in device_tokens(conn, seller_id).await? {
        enqueue(conn, &base(Channel::Fcm, token)).await?;
    }
    Ok(())
}

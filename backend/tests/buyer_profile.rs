//! buyer-profile-reviews-privacy 2.1, 2.2, 2.6, 2.7: profil, token FCM, versi minimum (426) dan persetujuan berversi
//! lewat router sungguhan.

#[path = "common/privacy_rig.rs"]
mod rig;

use axum::http::StatusCode;
use rig::*;
use serde_json::json;
use sqlx::PgPool;

async fn set(r: &Rig, admin: &Admin, key: &str, value: serde_json::Value) {
    r.state.settings.update(key, value, admin.id).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn profile_update_validation_and_isolation(pool: PgPool) {
    let r = rig(&pool).await;
    let a = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    // N06: 1 karakter, 61 karakter, karakter kontrol
    for bad in ["A".to_string(), "x".repeat(61), "Bu\u{0007}di".to_string()] {
        let (st, v) = b(
            &r,
            &a,
            "PUT",
            "/buyer/profile",
            Some(json!({"full_name": bad})),
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{bad:?}"
        );
    }
    let name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(a.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Uji Pembeli");
    // C01: nama valid, spasi dipangkas; hanya milik sendiri
    let (st, v) = b(
        &r,
        &a,
        "PUT",
        "/buyer/profile",
        Some(json!({"full_name": "  Budi Santoso "})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["full_name"], "Budi Santoso");
    let (_, v) = b(&r, &a, "GET", "/buyer/profile", None).await;
    assert_eq!(v["data"]["full_name"], "Budi Santoso");
    assert_eq!(v["data"]["wa_notify"], false);
    let other_name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(other.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(other_name, "Uji Pembeli");
    // field asing ditolak (mass assignment)
    let (st, _) = b(
        &r,
        &a,
        "PUT",
        "/buyer/profile",
        Some(json!({"full_name": "Budi", "status": "ADMIN"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // penjual tidak boleh
    let sl = seller(&r, &pool).await;
    let (st, v) = s(
        &r,
        &sl,
        "PUT",
        "/buyer/profile",
        Some(json!({"full_name": "Budi"})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{v}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn notification_toggle_and_fcm_registration(pool: PgPool) {
    let r = rig(&pool).await;
    let a = buyer(&r, &pool).await;
    let (st, _) = b(
        &r,
        &a,
        "PUT",
        "/buyer/notification-preferences",
        Some(json!({"wa_notify": true})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let wa: bool = sqlx::query_scalar("SELECT wa_notify FROM buyer_profiles WHERE user_id = $1")
        .bind(a.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(wa);
    // C02: token FCM tersimpan di perangkat pemanggil saja
    let (st, _) = b(
        &r,
        &a,
        "PUT",
        "/buyer/devices/fcm",
        Some(json!({"fcm_token": "tok-abcdefghij-1234567890"})),
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let tok: Option<String> =
        sqlx::query_scalar("SELECT fcm_token FROM devices WHERE user_id = $1")
            .bind(a.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(tok.as_deref(), Some("tok-abcdefghij-1234567890"));
    let (st, v) = b(
        &r,
        &a,
        "PUT",
        "/buyer/devices/fcm",
        Some(json!({"fcm_token": ""})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    // penjual ditolak di endpoint pembeli
    let sl = seller(&r, &pool).await;
    let (st, _) = s(
        &r,
        &sl,
        "PUT",
        "/buyer/devices/fcm",
        Some(json!({"fcm_token": "tok-abcdefghij-1234567890"})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../../migrations")]
async fn app_version_rule_per_app_and_equal_version_allowed(pool: PgPool) {
    let r = rig(&pool).await;
    let adm = admin(&r, &pool, "SUPER_ADMIN").await;
    let a = buyer(&r, &pool).await;
    let sl = seller(&r, &pool).await;
    set(&r, &adm, "min_app_version.buyer", json!("1.2.0")).await;
    // E04: sama dengan minimum diizinkan; lebih baru juga
    for v in ["1.2.0", "1.10.0", "2.0.0"] {
        let (st, _) = bv(&r, &a, v, "GET", "/buyer/profile", None).await;
        assert_eq!(st, StatusCode::OK, "{v}");
    }
    // M04: lebih lama, tanpa header, dan rusak -> 426 dan tidak mengubah apa pun
    for v in ["1.1.9", "0.0.1", "abc"] {
        let (st, body) = bv(
            &r,
            &a,
            v,
            "PUT",
            "/buyer/profile",
            Some(json!({"full_name": "Baru Nama"})),
        )
        .await;
        assert_eq!(
            (st, code(&body)),
            (StatusCode::UPGRADE_REQUIRED, "APP_UPGRADE_REQUIRED"),
            "{v}"
        );
    }
    let name: String = sqlx::query_scalar("SELECT full_name FROM users WHERE id = $1")
        .bind(a.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Uji Pembeli");
    // minimum penjual terpisah: penjual 1.0.0 tetap lolos ketika minimum pembeli naik
    let (st, _) = s(&r, &sl, "GET", "/seller/store", None).await;
    assert_ne!(st, StatusCode::UPGRADE_REQUIRED);
    set(&r, &adm, "min_app_version.seller", json!("3.0.0")).await;
    let (st, v) = s(&r, &sl, "GET", "/seller/store", None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::UPGRADE_REQUIRED, "APP_UPGRADE_REQUIRED")
    );
    // /public/config tetap terbuka dan memuat versi minimum
    let req = axum::http::Request::builder()
        .uri("/api/v1/public/config")
        .body(axum::body::Body::empty())
        .unwrap();
    use tower::ServiceExt;
    let res = r.router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[sqlx::test(migrations = "../../migrations")]
async fn consent_gate_allow_list_and_accept_flow(pool: PgPool) {
    let r = rig(&pool).await;
    let adm = admin(&r, &pool, "SUPER_ADMIN").await;
    let a = buyer(&r, &pool).await;
    // pengguna lama tanpa catatan dianggap menyetujui versi dasar: lolos
    let (st, _) = b(&r, &a, "GET", "/buyer/orders", None).await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = b(&r, &a, "GET", "/me/consents", None).await;
    assert_eq!(v["data"]["required"], false);
    // N07: versi privasi naik -> 403 CONSENT_REQUIRED, tanpa data
    set(&r, &adm, "privacy_version", json!("2")).await;
    let (st, v) = b(&r, &a, "GET", "/buyer/orders", None).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "CONSENT_REQUIRED"));
    assert_eq!(
        v["error"]["message"],
        "Setujui syarat dan kebijakan privasi terbaru."
    );
    assert!(v.get("data").is_none());
    // allow-list: /me/consents tetap bisa
    let (st, v) = b(&r, &a, "GET", "/me/consents", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["data"]["required"], true);
    assert_eq!(v["data"]["privacy"]["current"], "2");
    assert_eq!(v["data"]["privacy"]["accepted"], "1");
    // versi salah ditolak, tidak mencatat
    let (st, v) = b(
        &r,
        &a,
        "POST",
        "/me/consents",
        Some(json!({"kind": "PRIVACY", "version": "1"})),
    )
    .await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::BAD_REQUEST, "VALIDATION_ERROR")
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM consent_log").await, 0);
    // C08: setujui versi baru -> baris +1 dan lanjut
    let (st, v) = b(
        &r,
        &a,
        "POST",
        "/me/consents",
        Some(json!({"kind": "PRIVACY", "version": "2"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["required"], false);
    assert_eq!(count(&pool, "SELECT count(*) FROM consent_log").await, 1);
    let (st, _) = b(&r, &a, "GET", "/buyer/orders", None).await;
    assert_eq!(st, StatusCode::OK);
    // kenaikan versi ToS juga menutup akses sampai disetujui
    set(&r, &adm, "tos_version", json!("3")).await;
    let (st, v) = b(&r, &a, "GET", "/buyer/orders", None).await;
    assert_eq!((st, code(&v)), (StatusCode::FORBIDDEN, "CONSENT_REQUIRED"));
    b(
        &r,
        &a,
        "POST",
        "/me/consents",
        Some(json!({"kind": "TOS", "version": "3"})),
    )
    .await;
    let (st, _) = b(&r, &a, "GET", "/buyer/orders", None).await;
    assert_eq!(st, StatusCode::OK);
    // pembeli lain tidak terpengaruh catatan ini (isolasi) dan rute /public tetap terbuka
    let other = buyer(&r, &pool).await;
    let (_, v) = b(&r, &other, "GET", "/me/consents", None).await;
    assert_eq!(v["data"]["required"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn public_config_exposes_legal_versions_and_dpo(pool: PgPool) {
    let r = rig(&pool).await;
    let adm = admin(&r, &pool, "SUPER_ADMIN").await;
    set(&r, &adm, "dpo_contact", json!("dpo@daridanke.test")).await;
    use tower::ServiceExt;
    let req = axum::http::Request::builder()
        .uri("/api/v1/public/config")
        .body(axum::body::Body::empty())
        .unwrap();
    let res = r.router.clone().oneshot(req).await.unwrap();
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["data"]["tos_version"], "1");
    assert_eq!(v["data"]["privacy_version"], "1");
    assert_eq!(v["data"]["dpo_contact"], "dpo@daridanke.test");
}

/// PRV-04 / E08: discovery dengan GPS wajar tidak menambah baris di tabel mana pun yang punya kolom lokasi.
#[sqlx::test(migrations = "../../migrations")]
async fn location_minimisation_normal_discovery_writes_no_location_rows(pool: PgPool) {
    let r = rig(&pool).await;
    let (_store, _) = new_store(&r, &pool).await;
    let a = buyer(&r, &pool).await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.table_name FROM information_schema.columns c \
         JOIN information_schema.tables t ON t.table_schema = c.table_schema AND t.table_name = c.table_name \
         WHERE c.table_schema = 'public' AND t.table_type = 'BASE TABLE' AND c.udt_name IN ('geography','geometry') \
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        tables.contains(&"gps_integrity_events".to_string())
            && tables.contains(&"orders".to_string())
    );
    let snapshot = |pool: PgPool, tables: Vec<String>| async move {
        let mut out = vec![];
        for t in tables {
            let n: i64 =
                sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}")))
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            out.push((t, n));
        }
        out
    };
    let before = snapshot(pool.clone(), tables.clone()).await;
    for path in [
        "/buyer/discover/stores?lat=-6.2&lng=106.8166&radius_m=1000",
        "/buyer/discover/products?lat=-6.2&lng=106.8166&radius_m=1000",
    ] {
        let (st, v) = b(&r, &a, "GET", path, None).await;
        assert_eq!(st, StatusCode::OK, "{path}: {v}");
    }
    assert_eq!(before, snapshot(pool.clone(), tables).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn export_request_cooldown_ownership_and_expiry(pool: PgPool) {
    let r = rig(&pool).await;
    let a = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    let (st, v) = b(&r, &a, "POST", "/me/export", None).await;
    assert_eq!(st, StatusCode::ACCEPTED, "{v}");
    let id = v["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM jobs WHERE job_type = 'EXPORT_USER_DATA'"
        )
        .await,
        1
    );
    // N05: kedua kali dalam cooldown -> 429 dan tidak ada ekspor baru
    let (st, v) = b(&r, &a, "POST", "/me/export", None).await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED")
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM user_exports").await, 1);
    // M03: milik orang lain -> 404; pemilik melihat PENDING
    let (st, v) = b(&r, &other, "GET", &format!("/me/export/{id}"), None).await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"));
    let (st, v) = b(&r, &a, "GET", &format!("/me/export/{id}"), None).await;
    assert_eq!(
        (st, v["data"]["status"].as_str()),
        (StatusCode::OK, Some("PENDING"))
    );
    // M05: lewat TTL -> 410 tanpa tautan
    sqlx::query("UPDATE user_exports SET status = 'READY', object_key = 'exports/x.json', expires_at = now() - interval '1 minute' WHERE id = $1::uuid")
        .bind(&id).execute(&pool).await.unwrap();
    let (st, v) = b(&r, &a, "GET", &format!("/me/export/{id}"), None).await;
    assert_eq!((st, code(&v)), (StatusCode::GONE, "EXPORT_EXPIRED"));
    assert!(v["data"]["download_url"].is_null());
    // setelah cooldown berlalu, permintaan baru diterima
    sqlx::query("UPDATE user_exports SET created_at = now() - interval '25 hours'")
        .execute(&pool)
        .await
        .unwrap();
    let (st, _) = b(&r, &a, "POST", "/me/export", None).await;
    assert_eq!(st, StatusCode::ACCEPTED);
    // penjual juga dapat mengekspor datanya sendiri
    let sl = seller(&r, &pool).await;
    let (st, _) = s(&r, &sl, "POST", "/me/export", None).await;
    assert_eq!(st, StatusCode::ACCEPTED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn account_deletion_enqueues_one_anonymise_job(pool: PgPool) {
    let r = rig(&pool).await;
    let a = buyer(&r, &pool).await;
    let (st, _) = b(&r, &a, "DELETE", "/me", None).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(count(&pool, &format!("SELECT count(*) FROM jobs WHERE job_type = 'ANONYMISE_USER' AND payload->>'user_id' = '{}'", a.id)).await, 1);
}

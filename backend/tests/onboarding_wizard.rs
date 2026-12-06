//! store-onboarding-kyc 2.1: draft, lanjut dari langkah terakhir, dan submit menjadi PENDING_REVIEW (tingkat layanan).

use api::config::{AuthSettings, Config, NotifySettings};
use serde_json::json;
use services::onboarding::{OnboardError, OnboardingInput};
use sqlx::PgPool;
use uuid::Uuid;

const NIK: &str = "3173010101900001";

fn state(pool: &PgPool) -> api::state::AppState {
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
    api::state::Inner::new_with_s3(config, pool.clone(), None, None)
}

async fn owner(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO users (id, role, phone_e164, password_hash, full_name, status) \
         VALUES ($1, 'SELLER', $2, 'argon2id$x', 'Uji', 'ACTIVE')",
    )
    .bind(id)
    .bind(format!("+62812{:08}", id.as_u128() % 100_000_000))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn media(pool: &PgPool, owner: Uuid, purpose: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO media_files (id, owner_id, purpose, object_key, mime_type, size_bytes, verified_at) \
         VALUES ($1, $2, $3, $4, 'image/png', 1000, now())",
    )
    .bind(id)
    .bind(owner)
    .bind(purpose)
    .bind(format!("k/{id}"))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn input(pool: &PgPool, o: Uuid) -> OnboardingInput {
    serde_json::from_value(json!({
        "name": "Warung Wizard", "description": "Sayur", "address_text": "Jl. Melati 3",
        "location": {"lat": -6.1865, "lng": 106.8341}, "radius_m": 1500, "ktp_nik": NIK,
        "media": {
            "ktp": media(pool, o, "KTP").await,
            "selfie_ktp": media(pool, o, "SELFIE").await,
            "store_front": media(pool, o, "STORE").await,
        },
        "accept_partner_terms": true,
    }))
    .unwrap()
}

async fn save_draft(pool: &PgPool, o: Uuid, step: i16, data: serde_json::Value) {
    sqlx::query(
        "INSERT INTO store_onboarding_drafts (owner_id, step, data) VALUES ($1, $2, $3) \
         ON CONFLICT (owner_id) DO UPDATE SET step = $2, data = $3, updated_at = now()",
    )
    .bind(o)
    .bind(step)
    .bind(data)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn draft_ditimpa_dan_dilanjutkan_dari_langkah_terakhir(pool: PgPool) {
    let o = owner(&pool).await;
    save_draft(&pool, o, 1, json!({"name": "Warung A"})).await;
    save_draft(
        &pool,
        o,
        3,
        json!({"name": "Warung A", "address_text": "Jl. X"}),
    )
    .await;
    let (step, data): (i16, serde_json::Value) =
        sqlx::query_as("SELECT step, data FROM store_onboarding_drafts WHERE owner_id = $1")
            .bind(o)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(step, 3);
    assert_eq!(data["address_text"], "Jl. X");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM store_onboarding_drafts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1, "satu draft per pemilik");
}

#[sqlx::test(migrations = "../../migrations")]
async fn submit_membuat_toko_pending_review_dan_menghapus_draft(pool: PgPool) {
    let st = state(&pool);
    let o = owner(&pool).await;
    save_draft(&pool, o, 4, json!({"name": "Warung Wizard"})).await;
    let id = st
        .onboarding
        .submit(o, &input(&pool, o).await)
        .await
        .unwrap();

    let (status, last4, has_enc, owner_id): (String, String, bool, Uuid) = sqlx::query_as(
        "SELECT status::text, ktp_last4, ktp_enc IS NOT NULL, owner_id FROM stores WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), last4.as_str(), has_enc, owner_id),
        ("PENDING_REVIEW", "0001", true, o)
    );
    let docs: i64 = sqlx::query_scalar("SELECT count(*) FROM store_documents WHERE store_id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(docs, 3, "KTP, SELFIE_KTP, STORE_FRONT");
    let drafts: i64 =
        sqlx::query_scalar("SELECT count(*) FROM store_onboarding_drafts WHERE owner_id = $1")
            .bind(o)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(drafts, 0, "draft dibersihkan setelah submit");
}

#[sqlx::test(migrations = "../../migrations")]
async fn submit_ditolak_tanpa_persetujuan_atau_dua_kali(pool: PgPool) {
    let st = state(&pool);
    let o = owner(&pool).await;
    let mut i = input(&pool, o).await;
    i.accept_partner_terms = false;
    assert_eq!(
        st.onboarding.submit(o, &i).await.unwrap_err(),
        OnboardError::Validation("accept_partner_terms", "REQUIRED", None)
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM stores")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "tidak ada toko setengah jadi");
    i.accept_partner_terms = true;
    st.onboarding.submit(o, &i).await.unwrap();
    assert!(matches!(
        st.onboarding.submit(o, &input(&pool, o).await).await,
        Err(OnboardError::AlreadyExists(_))
    ));
}

#[sqlx::test(migrations = "../../migrations")]
async fn e06_toko_rejected_dikirim_ulang_menjadi_pending_review(pool: PgPool) {
    let st = state(&pool);
    let o = owner(&pool).await;
    let id = st
        .onboarding
        .submit(o, &input(&pool, o).await)
        .await
        .unwrap();
    // Toko ACTIVE tetap 409.
    sqlx::query("UPDATE stores SET status = 'ACTIVE' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        st.onboarding.submit(o, &input(&pool, o).await).await,
        Err(OnboardError::AlreadyExists(_))
    ));

    sqlx::query(
        "UPDATE stores SET status = 'REJECTED', status_reason = 'Foto buram' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let mut again = input(&pool, o).await;
    again.name = "Warung Diperbaiki".into();
    let id2 = st.onboarding.submit(o, &again).await.unwrap();
    assert_eq!(id2, id, "baris toko yang sama dipakai ulang");
    let (status, name): (String, String) = sqlx::query_as(
        "SELECT status::text, name FROM stores WHERE id = $1 AND status_reason IS NULL",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), name.as_str()),
        ("PENDING_REVIEW", "Warung Diperbaiki")
    );
    let docs: i64 = sqlx::query_scalar("SELECT count(*) FROM store_documents WHERE store_id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(docs, 3, "dokumen lama diganti, bukan ditumpuk");
}

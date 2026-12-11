//! buyer-profile-reviews-privacy 2.3-2.5: ulasan terverifikasi, agregat rating dan moderasi admin lewat router sungguhan.

#[path = "common/privacy_rig.rs"]
mod rig;

use axum::http::StatusCode;
use rig::*;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

async fn agg(pool: &PgPool, store: Uuid) -> (Option<String>, i32) {
    sqlx::query_as("SELECT rating_avg::text, rating_count FROM stores WHERE id = $1")
        .bind(store)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn review(
    r: &Rig,
    a: &Actor,
    order: Uuid,
    rating: i64,
    comment: &str,
) -> (StatusCode, Value) {
    b(
        r,
        a,
        "POST",
        &format!("/buyer/orders/{order}/review"),
        Some(json!({"rating": rating, "comment": comment})),
    )
    .await
}

#[sqlx::test(migrations = "../../migrations")]
async fn review_rules_status_once_validation_idor_and_role(pool: PgPool) {
    let r = rig(&pool).await;
    let (store, _) = new_store(&r, &pool).await;
    let a = buyer(&r, &pool).await;
    let other = buyer(&r, &pool).await;
    let done = new_order(&pool, a.id, store, "COMPLETED").await;
    let paid = new_order(&pool, a.id, store, "DELIVERED_PAID").await;
    let busy = new_order(&pool, a.id, store, "PREPARING").await;
    // N01: rating di luar 1-5 dan komentar 501
    for (rating, c) in [(0, "ok"), (6, "ok"), (4, &"x".repeat(501)[..])] {
        let (st, v) = review(&r, &a, done, rating, c).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::BAD_REQUEST, "VALIDATION_ERROR"),
            "{rating}"
        );
    }
    assert_eq!(count(&pool, "SELECT count(*) FROM reviews").await, 0);
    // N02: belum selesai
    let (st, v) = review(&r, &a, busy, 5, "").await;
    assert_eq!(
        (st, code(&v)),
        (StatusCode::CONFLICT, "INVALID_STATE_TRANSITION")
    );
    assert_eq!(v["error"]["message"], "Pesanan belum dapat diulas.");
    // N04: order pembeli lain -> 404, juga order tak ada
    let (st, v) = review(&r, &other, done, 5, "").await;
    assert_eq!((st, code(&v)), (StatusCode::NOT_FOUND, "NOT_FOUND"));
    let (st, _) = review(&r, &a, Uuid::new_v4(), 5, "").await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // M01: penjual
    let sl = seller(&r, &pool).await;
    let (st, v) = s(
        &r,
        &sl,
        "POST",
        &format!("/buyer/orders/{done}/review"),
        Some(json!({"rating": 5})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{v}");
    assert_eq!(count(&pool, "SELECT count(*) FROM reviews").await, 0);
    // C03: sukses di COMPLETED; komentar opsional di DELIVERED_PAID
    let (st, v) = review(&r, &a, done, 4, "Segar dan cepat").await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["data"]["rating"], 4);
    let (st, _) = b(
        &r,
        &a,
        "POST",
        &format!("/buyer/orders/{paid}/review"),
        Some(json!({"rating": 5})),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    // N03: kedua kali
    let (st, v) = review(&r, &a, done, 1, "lagi").await;
    assert_eq!((st, code(&v)), (StatusCode::CONFLICT, "ALREADY_EXISTS"));
    assert_eq!(count(&pool, "SELECT count(*) FROM reviews").await, 2);
    // agregat dihitung dalam transaksi yang sama: (4+5)/2
    assert_eq!(agg(&pool, store).await, (Some("4.50".into()), 2));
    // detail order memberi tahu sudah diulas (tombol hilang)
    let (_, v) = b(&r, &a, "GET", &format!("/buyer/orders/{done}"), None).await;
    assert_eq!(v["data"]["reviewed"], true);
    let (_, v) = b(&r, &a, "GET", &format!("/buyer/orders/{busy}"), None).await;
    assert_eq!(v["data"]["reviewed"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn review_comment_is_sanitised(pool: PgPool) {
    let r = rig(&pool).await;
    let (store, _) = new_store(&r, &pool).await;
    let a = buyer(&r, &pool).await;
    let o = new_order(&pool, a.id, store, "COMPLETED").await;
    // E01: tag HTML dan karakter kontrol; tersimpan tersanitasi
    let (st, v) = review(&r, &a, o, 5, "<script>alert(1)</script>Mantap\u{0007}!").await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let stored: String = sqlx::query_scalar("SELECT comment FROM reviews")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        !stored.contains('<') && !stored.contains('>') && !stored.contains('\u{0007}'),
        "{stored}"
    );
    assert!(stored.contains("Mantap"));
    // komentar kosong disimpan sebagai NULL
    let o2 = new_order(&pool, a.id, store, "COMPLETED").await;
    let (st, _) = review(&r, &a, o2, 3, "   ").await;
    assert_eq!(st, StatusCode::CREATED);
    let nulls = count(&pool, "SELECT count(*) FROM reviews WHERE comment IS NULL").await;
    assert_eq!(nulls, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn aggregates_follow_hide_unhide_and_null_case(pool: PgPool) {
    let r = rig(&pool).await;
    let (store, _) = new_store(&r, &pool).await;
    let a = buyer(&r, &pool).await;
    let ops = admin(&r, &pool, "OPS_ADMIN").await;
    let (o1, o2) = (
        new_order(&pool, a.id, store, "COMPLETED").await,
        new_order(&pool, a.id, store, "COMPLETED").await,
    );
    assert_eq!(agg(&pool, store).await, (None, 0));
    review(&r, &a, o1, 5, "bagus").await;
    review(&r, &a, o2, 3, "biasa").await;
    assert_eq!(agg(&pool, store).await, (Some("4.00".into()), 2));
    // admin melihat daftar (termasuk yang tersembunyi) dan menyembunyikan
    let (st, v) = adm(
        &r,
        &ops,
        "GET",
        &format!("/admin/reviews?store_id={store}"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let items = v["data"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let r3 = items.iter().find(|i| i["rating"] == 3).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (st, v) = adm(
        &r,
        &ops,
        "POST",
        &format!("/admin/reviews/{r3}/hide"),
        Some(json!({"reason": "Kata kasar"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["is_hidden"], true);
    assert_eq!(agg(&pool, store).await, (Some("5.00".into()), 1));
    // E02: pembeli tidak melihat ulasan tersembunyi
    let (_, v) = b(
        &r,
        &a,
        "GET",
        &format!("/buyer/stores/{store}/reviews"),
        None,
    )
    .await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    // audit tertulis
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'REVIEW_HIDE'"
        )
        .await,
        1
    );
    // menyembunyikan lagi: idempoten, agregat tetap, tanpa audit ganda
    let (st, _) = adm(
        &r,
        &ops,
        "POST",
        &format!("/admin/reviews/{r3}/hide"),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM admin_audit_logs WHERE action = 'REVIEW_HIDE'"
        )
        .await,
        1
    );
    // E03: ulasan terakhir disembunyikan -> NULL dan 0
    let r5 = items.iter().find(|i| i["rating"] == 5).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    adm(
        &r,
        &ops,
        "POST",
        &format!("/admin/reviews/{r5}/hide"),
        Some(json!({})),
    )
    .await;
    assert_eq!(agg(&pool, store).await, (None, 0));
    // tampilkan kembali
    let (st, v) = adm(
        &r,
        &ops,
        "POST",
        &format!("/admin/reviews/{r3}/unhide"),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(agg(&pool, store).await, (Some("3.00".into()), 1));
    // id tak dikenal
    let (st, _) = adm(
        &r,
        &ops,
        "POST",
        &format!("/admin/reviews/{}/hide", Uuid::new_v4()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn admin_moderation_permissions(pool: PgPool) {
    let r = rig(&pool).await;
    let (store, _) = new_store(&r, &pool).await;
    let a = buyer(&r, &pool).await;
    let o = new_order(&pool, a.id, store, "COMPLETED").await;
    review(&r, &a, o, 4, "ok").await;
    let rid: Uuid = sqlx::query_scalar("SELECT id FROM reviews")
        .fetch_one(&pool)
        .await
        .unwrap();
    // M02: MEDIATOR dan SUPPORT ditolak (baca dan ubah), ulasan tidak berubah
    for role in ["DISPUTE_MEDIATOR", "SUPPORT_VIEWER"] {
        let x = admin(&r, &pool, role).await;
        let (st, v) = adm(&r, &x, "GET", "/admin/reviews", None).await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{role}"
        );
        let (st, v) = adm(
            &r,
            &x,
            "POST",
            &format!("/admin/reviews/{rid}/hide"),
            Some(json!({})),
        )
        .await;
        assert_eq!(
            (st, code(&v)),
            (StatusCode::FORBIDDEN, "FORBIDDEN_ROLE"),
            "{role}"
        );
    }
    assert_eq!(
        count(&pool, "SELECT count(*) FROM reviews WHERE is_hidden").await,
        0
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM admin_audit_logs").await,
        0
    );
    // SUPER boleh; pembeli (bukan admin) tidak punya akses sama sekali
    let sup = admin(&r, &pool, "SUPER_ADMIN").await;
    let (st, _) = adm(
        &r,
        &sup,
        "POST",
        &format!("/admin/reviews/{rid}/hide"),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = b(&r, &a, "GET", "/admin/reviews", None).await;
    assert!(
        st == StatusCode::UNAUTHORIZED || st == StatusCode::FORBIDDEN,
        "{st}"
    );
}

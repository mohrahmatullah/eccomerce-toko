//! hardening-release 3.6 (RUNBOOK-01): `sessions:revoke-all` mencabut semua refresh token dan menolak
//! access token lama dengan TOKEN_EXPIRED lewat setting `auth_min_iat` [DERIVED].

#[path = "common/privacy_rig.rs"]
mod rig;

use chrono::{Duration, Utc};
use rig::*;
use services::auth::AuthError;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn revoke_all_rejects_old_access_tokens_and_revokes_refresh(pool: PgPool) {
    let r = rig(&pool).await;
    let buyer_a = buyer(&r, &pool).await;
    let seller_a = seller(&r, &pool).await;
    let admin_a = admin(&r, &pool, "SUPER_ADMIN").await;
    assert!(r
        .state
        .auth
        .authenticate(&buyer_a.token, BUYER_APP)
        .await
        .is_ok());

    let at = Utc::now() + Duration::seconds(5);
    let n = cli::sessions_revoke_all(&pool, at, None).await.unwrap();
    assert!(n >= 3, "refresh token tercabut: {n}");

    assert!(matches!(
        r.state.auth.authenticate(&buyer_a.token, BUYER_APP).await,
        Err(AuthError::TokenExpired)
    ));
    assert!(matches!(
        r.state.auth.authenticate(&seller_a.token, SELLER_APP).await,
        Err(AuthError::TokenExpired)
    ));
    assert!(r
        .state
        .auth
        .admin_authenticate(&admin_a.token)
        .await
        .is_err());
    let live: i64 =
        sqlx::query_scalar("SELECT count(*) FROM refresh_tokens WHERE revoked_at IS NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(live, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoke_all_is_idempotent_and_never_lowers_min_iat(pool: PgPool) {
    let late = Utc::now() + Duration::seconds(100);
    cli::sessions_revoke_all(&pool, late, None).await.unwrap();
    // pemanggilan dengan jam lebih awal tidak menurunkan ambang (token baru tidak boleh hidup lagi)
    cli::sessions_revoke_all(&pool, Utc::now(), None)
        .await
        .unwrap();
    let v: i64 = sqlx::query_scalar(
        "SELECT (value #>> '{}')::bigint FROM system_settings WHERE key='auth_min_iat'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(v, late.timestamp());
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoke_all_records_history_when_operator_given(pool: PgPool) {
    let r = rig(&pool).await;
    let a = admin(&r, &pool, "SUPER_ADMIN").await;
    cli::sessions_revoke_all(&pool, Utc::now(), Some(a.id))
        .await
        .unwrap();
    let h: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM system_settings_history WHERE key='auth_min_iat' AND changed_by=$1",
    )
    .bind(a.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(h, 1);
}

//! Query endpoint publik: statistik dan pohon kategori (tanpa data pribadi).

use sqlx::PgPool;
use uuid::Uuid;

pub async fn stats(pool: &PgPool) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM stores WHERE status = 'ACTIVE'),
                (SELECT count(*) FROM orders WHERE status = 'COMPLETED')",
    )
    .fetch_one(pool)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategoryRow {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
}

/// Kategori aktif dan tidak terlarang, urut `sort_order`.
pub async fn active_categories(pool: &PgPool) -> Result<Vec<CategoryRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, parent_id, name, slug, icon FROM categories
         WHERE is_active AND NOT is_prohibited ORDER BY sort_order, name",
    )
    .fetch_all(pool)
    .await
}

/// Jumlah migrasi yang sudah diterapkan (sukses) menurut `_sqlx_migrations`.
pub async fn applied_migrations(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
}

pub async fn ping(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(pool).await.map(|_| ())
}

/// Efek uji E2E (baris `jobs` bertipe TEST_EFFECT); hanya dipakai rute `/_test`.
pub async fn insert_test_effect(pool: &PgPool, label: &str) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, status)
         VALUES ($1, 'TEST_EFFECT', now() + interval '100 years', jsonb_build_object('label', $2::text), 'DONE')",
    )
    .bind(id)
    .bind(label)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn count_test_effects(pool: &PgPool, label: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM jobs WHERE job_type='TEST_EFFECT' AND payload->>'label' = $1",
    )
    .bind(label)
    .fetch_one(pool)
    .await
}

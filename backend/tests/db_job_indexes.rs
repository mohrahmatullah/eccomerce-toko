//! notifications-worker 1.2: `jobs_due_idx` dan `outbox_due_idx` dipakai planner untuk kueri runner/pengirim.
//! Dengan banyak baris selesai dan sedikit baris jatuh tempo, rencana kueri harus memakai indeks parsial.

use sqlx::PgPool;

async fn plan(pool: &PgPool, sql: &str) -> String {
    let rows: Vec<String> =
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("EXPLAIN (COSTS OFF) {sql}")))
            .fetch_all(pool)
            .await
            .unwrap();
    rows.join("\n")
}

#[sqlx::test(migrations = "../../migrations")]
async fn runner_and_sender_queries_use_partial_indexes(pool: PgPool) {
    // 20.000 job DONE + 20 PENDING; 20.000 outbox SENT + 20 QUEUED
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, status) \
         SELECT gen_random_uuid(), 'T', now() - interval '1 day', '{}', \
                CASE WHEN g <= 20 THEN 'PENDING'::job_status ELSE 'DONE'::job_status END \
         FROM generate_series(1, 20000) g",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO notification_outbox (id, channel, to_address, template, params, status) \
         SELECT gen_random_uuid(), 'FCM', 't', 'x', '{}', \
                CASE WHEN g <= 20 THEN 'QUEUED'::notif_status ELSE 'SENT'::notif_status END \
         FROM generate_series(1, 20000) g",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE jobs").execute(&pool).await.unwrap();
    sqlx::query("ANALYZE notification_outbox")
        .execute(&pool)
        .await
        .unwrap();

    let jobs = plan(
        &pool,
        "SELECT id FROM jobs WHERE status='PENDING' AND run_at <= now() ORDER BY run_at LIMIT 50",
    )
    .await;
    assert!(jobs.contains("jobs_due_idx"), "jobs: {jobs}");
    assert!(!jobs.contains("Seq Scan"), "jobs: {jobs}");

    let outbox = plan(
        &pool,
        "SELECT id FROM notification_outbox WHERE status IN ('QUEUED','FAILED') AND attempts < 8 \
         AND next_attempt_at <= now() ORDER BY next_attempt_at LIMIT 50",
    )
    .await;
    assert!(outbox.contains("outbox_due_idx"), "outbox: {outbox}");
    assert!(!outbox.contains("Seq Scan"), "outbox: {outbox}");
}

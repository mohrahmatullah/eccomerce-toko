//! buyer-profile-reviews-privacy: ulasan terverifikasi dan agregat rating toko.
//! Agregat selalu dihitung ulang dari ulasan tidak tersembunyi dalam transaksi yang sama dengan perubahannya.

use sqlx::PgConnection;
use uuid::Uuid;

/// `rating_avg` (2 desimal, NULL bila tanpa ulasan) dan `rating_count` dari ulasan yang tidak disembunyikan.
pub async fn recompute_store(conn: &mut PgConnection, store_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE stores SET \
           rating_avg = (SELECT round(avg(rating)::numeric, 2) FROM reviews WHERE store_id = $1 AND NOT is_hidden), \
           rating_count = (SELECT count(*)::int FROM reviews WHERE store_id = $1 AND NOT is_hidden) \
         WHERE id = $1",
    )
    .bind(store_id)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReviewError {
    NotFound,
    NotReviewable,
    AlreadyExists,
}

/// Simpan ulasan satu kali per order milik `buyer_id`; status harus `DELIVERED_PAID`/`COMPLETED`.
/// Mengembalikan `(review_id, store_id)`.
pub async fn create(
    conn: &mut PgConnection,
    buyer_id: Uuid,
    order_id: Uuid,
    rating: i16,
    comment: Option<&str>,
) -> Result<(Uuid, Uuid), ReviewErrorOrDb> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT store_id, status::text FROM orders WHERE id = $1 AND buyer_id = $2 FOR UPDATE",
    )
    .bind(order_id)
    .bind(buyer_id)
    .fetch_optional(&mut *conn)
    .await?;
    let (store_id, status) = row.ok_or(ReviewError::NotFound)?;
    if !matches!(status.as_str(), "DELIVERED_PAID" | "COMPLETED") {
        return Err(ReviewError::NotReviewable.into());
    }
    let id = Uuid::new_v4();
    let inserted = sqlx::query(
        "INSERT INTO reviews (id, order_id, buyer_id, store_id, rating, comment) VALUES ($1,$2,$3,$4,$5,$6) \
         ON CONFLICT (order_id) DO NOTHING",
    )
    .bind(id)
    .bind(order_id)
    .bind(buyer_id)
    .bind(store_id)
    .bind(rating)
    .bind(comment)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(ReviewError::AlreadyExists.into());
    }
    recompute_store(conn, store_id).await?;
    Ok((id, store_id))
}

/// Sembunyikan/tampilkan ulasan. `Ok(None)`: id tak dikenal. `Ok(Some((store_id, changed)))`:
/// `changed=false` bila sudah dalam keadaan itu (idempoten, agregat tidak berubah).
pub async fn set_hidden(
    conn: &mut PgConnection,
    review_id: Uuid,
    hidden: bool,
    reason: Option<&str>,
) -> Result<Option<(Uuid, bool)>, sqlx::Error> {
    let cur: Option<(Uuid, bool)> =
        sqlx::query_as("SELECT store_id, is_hidden FROM reviews WHERE id = $1 FOR UPDATE")
            .bind(review_id)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((store_id, was)) = cur else {
        return Ok(None);
    };
    if was == hidden {
        return Ok(Some((store_id, false)));
    }
    sqlx::query(
        "UPDATE reviews SET is_hidden = $2, hidden_at = CASE WHEN $2 THEN now() END, hidden_reason = CASE WHEN $2 THEN $3 END WHERE id = $1",
    )
    .bind(review_id)
    .bind(hidden)
    .bind(reason)
    .execute(&mut *conn)
    .await?;
    recompute_store(conn, store_id).await?;
    Ok(Some((store_id, true)))
}

#[derive(Debug)]
pub enum ReviewErrorOrDb {
    Review(ReviewError),
    Db(sqlx::Error),
}

impl From<ReviewError> for ReviewErrorOrDb {
    fn from(e: ReviewError) -> Self {
        Self::Review(e)
    }
}
impl From<sqlx::Error> for ReviewErrorOrDb {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

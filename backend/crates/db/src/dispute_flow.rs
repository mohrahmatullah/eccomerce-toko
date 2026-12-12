//! disputes-refunds: use case transaksional sengketa dan refund (T14, T16–T21, T20). Semua fungsi berjalan di
//! transaksi pemanggil. Urutan kunci selalu: baris pesanan (`order_flow::lock`) lalu baris sengketa, sehingga dua
//! keputusan bersamaan berurutan dan yang kedua melihat status akhir (`Invalid`, tidak ada ledger ganda).

use crate::order_flow::{self, Change, FlowError, Locked, Published, Scope};
use crate::order_notify;
use chrono::{DateTime, Duration, Utc};
use domain::disputes::{self, Decision, DecisionError, FormShape, Reason, Refund};
use domain::order_state::{Actor, Status};
use serde_json::{json, Value};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

#[derive(Debug)]
pub enum DisputeError {
    NotFound,
    /// `INVALID_STATE_TRANSITION`.
    Invalid,
    AlreadyExists,
    WindowClosed,
    /// (field, issue, pesan) -> `VALIDATION_ERROR`.
    Validation(Vec<(&'static str, &'static str)>, &'static str),
    MessageLimit,
    Flow(FlowError),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for DisputeError {
    fn from(e: sqlx::Error) -> Self {
        DisputeError::Db(e)
    }
}
impl From<FlowError> for DisputeError {
    fn from(e: FlowError) -> Self {
        match e {
            FlowError::NotFound => DisputeError::NotFound,
            FlowError::Invalid => DisputeError::Invalid,
            e => DisputeError::Flow(e),
        }
    }
}
impl From<crate::outbox::OutboxError> for DisputeError {
    fn from(e: crate::outbox::OutboxError) -> Self {
        DisputeError::Db(sqlx::Error::Protocol(e.to_string()))
    }
}

/// Setting yang dipakai use case (dibaca pemanggil dari `system_settings`).
#[derive(Debug, Clone)]
pub struct Cfg {
    pub window_h: i64,
    pub seller_h: i64,
    pub sla_h: i64,
    pub refund_h: i64,
    pub contest_h: i64,
    pub strike_days: i64,
    pub app_url: String,
}

macro_rules! active {
    () => {
        "('OPEN','SELLER_RESPONDED','UNDER_REVIEW')"
    };
}

fn form_reason(inp: &OpenInput<'_>) -> Result<Reason, DisputeError> {
    inp.reason
        .ok_or_else(|| bad("reason", "REQUIRED", "Data komplain tidak valid."))
}

fn bad(field: &'static str, issue: &'static str, msg: &'static str) -> DisputeError {
    DisputeError::Validation(vec![(field, issue)], msg)
}

fn job(
    kind: &'static str,
    order_id: Uuid,
    at: DateTime<Utc>,
    suffix: &str,
) -> (String, Uuid, DateTime<Utc>, String) {
    (
        kind.to_owned(),
        order_id,
        at,
        format!("{kind}:{order_id}{suffix}"),
    )
}

async fn enqueue(
    conn: &mut PgConnection,
    j: (String, Uuid, DateTime<Utc>, String),
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, job_type, run_at, payload, dedupe_key) VALUES ($1,$2,$3,$4,$5) \
         ON CONFLICT (dedupe_key) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(j.0)
    .bind(j.2)
    .bind(json!({ "order_id": j.1.to_string() }))
    .bind(j.3)
    .execute(conn)
    .await?;
    Ok(())
}

async fn insert_evidence(
    conn: &mut PgConnection,
    dispute: Uuid,
    by: Uuid,
    side: &str,
    media: &[Uuid],
) -> Result<(), sqlx::Error> {
    for m in media {
        sqlx::query(
            "INSERT INTO dispute_evidence (id, dispute_id, submitted_by, media_id, side) VALUES ($1,$2,$3,$4,$5::actor_type)",
        )
        .bind(Uuid::new_v4())
        .bind(dispute)
        .bind(by)
        .bind(m)
        .bind(side)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn insert_message(
    conn: &mut PgConnection,
    dispute: Uuid,
    sender: Uuid,
    role: &str,
    to_role: Option<&str>,
    body: &str,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO dispute_messages (dispute_id, sender_id, sender_role, to_role, body) \
         VALUES ($1,$2,$3::actor_type,$4::actor_type,$5) RETURNING id",
    )
    .bind(dispute)
    .bind(sender)
    .bind(role)
    .bind(to_role)
    .bind(body)
    .fetch_one(conn)
    .await
}

// ------------------------------------------------------------------ T14 / T16 / T21

pub struct OpenInput<'a> {
    /// Alasan dari form; diabaikan untuk T21 (`DELIVERY_FAILED_CONTEST`).
    pub reason: Option<Reason>,
    pub description: &'a str,
    pub requested_amount: i64,
    /// `[{order_item_id, qty}]`.
    pub items: Vec<(Uuid, f64)>,
    pub photos: Vec<Uuid>,
    pub videos: Vec<Uuid>,
}

#[derive(Debug, Clone)]
pub struct Opened {
    pub dispute_id: Uuid,
    pub edge: &'static str,
    pub published: Published,
    pub seller_deadline_at: DateTime<Utc>,
    pub admin_sla_at: DateTime<Utc>,
}

pub async fn open(
    conn: &mut PgConnection,
    order_id: Uuid,
    buyer: Uuid,
    inp: &OpenInput<'_>,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<Opened, DisputeError> {
    let o = order_flow::lock(conn, order_id, Scope::Buyer(buyer)).await?;
    let active: bool = sqlx::query_scalar(concat!(
        "SELECT EXISTS (SELECT 1 FROM disputes WHERE order_id = $1 AND status IN ",
        active!(),
        ")"
    ))
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    if active {
        return Err(DisputeError::AlreadyExists);
    }
    let t = sqlx::query(
        "SELECT delivered_at, delivery_failed_at, delivery_failed_final_at, \
                EXISTS (SELECT 1 FROM disputes WHERE order_id = $1) AS had \
         FROM orders WHERE id = $1",
    )
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    let (edge, reason, contest_deadline) = match o.status {
        Status::OutForDelivery => ("T14", form_reason(inp)?, None),
        Status::DeliveredPaid => {
            let at: Option<DateTime<Utc>> = t.get("delivered_at");
            if !at.is_some_and(|d| disputes::window_open(d, cfg.window_h, now)) {
                return Err(DisputeError::WindowClosed);
            }
            ("T16", form_reason(inp)?, None)
        }
        Status::DeliveryFailed => {
            let at: Option<DateTime<Utc>> = t.get("delivery_failed_at");
            let fin: Option<DateTime<Utc>> = t.get("delivery_failed_final_at");
            let had: bool = t.get("had");
            let Some(at) = at else {
                return Err(DisputeError::WindowClosed);
            };
            if fin.is_some() || had || !disputes::window_open(at, cfg.contest_h, now) {
                return Err(DisputeError::WindowClosed);
            }
            (
                "T21",
                Reason::DeliveryFailedContest,
                Some(at + Duration::hours(cfg.contest_h)),
            )
        }
        _ => return Err(DisputeError::Invalid),
    };
    let violations = disputes::validate_form(&FormShape {
        reason,
        desc_chars: inp.description.chars().count(),
        photos: inp.photos.len(),
        videos: inp.videos.len(),
        requested_amount: inp.requested_amount,
        total_amount: o.total_amount,
    });
    if !violations.is_empty() {
        return Err(DisputeError::Validation(
            violations,
            "Data komplain tidak valid.",
        ));
    }
    let mut items = vec![];
    for (item, qty) in &inp.items {
        let ordered: Option<f64> = sqlx::query_scalar(
            "SELECT qty::float8 FROM order_items WHERE id = $1 AND order_id = $2",
        )
        .bind(item)
        .bind(order_id)
        .fetch_optional(&mut *conn)
        .await?;
        match ordered {
            Some(max) if *qty > 0.0 && *qty <= max => {
                items.push(json!({"order_item_id": item.to_string(), "qty": qty}));
            }
            _ => {
                return Err(DisputeError::Validation(
                    vec![("items", "INVALID_ITEM")],
                    "Data komplain tidak valid.",
                ))
            }
        }
    }
    let id = Uuid::new_v4();
    let seller_deadline = now + Duration::hours(cfg.seller_h);
    let sla = now + Duration::hours(cfg.sla_h);
    sqlx::query(
        "INSERT INTO disputes (id, order_id, opened_by, reason, description, requested_amount, items, status, \
                               seller_deadline_at, admin_sla_at, contest_deadline_at) \
         VALUES ($1,$2,$3,$4::dispute_reason,$5,$6,$7,'OPEN',$8,$9,$10)",
    )
    .bind(id)
    .bind(order_id)
    .bind(buyer)
    .bind(reason.as_str())
    .bind(inp.description)
    .bind(inp.requested_amount)
    .bind(Value::Array(items))
    .bind(seller_deadline)
    .bind(sla)
    .bind(contest_deadline)
    .execute(&mut *conn)
    .await?;
    let media: Vec<Uuid> = inp.photos.iter().chain(&inp.videos).copied().collect();
    insert_evidence(conn, id, buyer, "BUYER", &media).await?;
    let published = order_flow::change(
        conn,
        &o,
        &Change {
            to: Status::Disputed,
            actor: Actor::Buyer,
            actor_id: Some(buyer),
            reason: Some(reason.as_str()),
            meta: json!({"dispute_id": id.to_string(), "edge": edge}),
        },
        now,
    )
    .await?;
    if reason != Reason::DeliveryFailedContest {
        enqueue(
            conn,
            job("DISPUTE_SELLER_DEADLINE", order_id, seller_deadline, ""),
        )
        .await?;
    }
    enqueue(conn, job("DISPUTE_ADMIN_SLA_ALERT", order_id, sla, "")).await?;
    order_notify::dispute_opened(conn, order_id, &cfg.app_url).await?;
    Ok(Opened {
        dispute_id: id,
        edge,
        published,
        seller_deadline_at: seller_deadline,
        admin_sla_at: sla,
    })
}

// ------------------------------------------------------------------ penguncian

#[derive(Debug, Clone)]
pub struct DisputeRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub opened_by: Uuid,
    pub reason: String,
    pub status: String,
    pub requested_amount: i64,
    pub seller_deadline_at: DateTime<Utc>,
    pub return_required: bool,
    pub return_status: String,
}

impl DisputeRow {
    pub fn active(&self) -> bool {
        matches!(
            self.status.as_str(),
            "OPEN" | "SELLER_RESPONDED" | "UNDER_REVIEW"
        )
    }
    pub fn contest(&self) -> bool {
        self.reason == "DELIVERY_FAILED_CONTEST"
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Who {
    Buyer(Uuid),
    /// `owner_id` toko.
    Seller(Uuid),
    Any,
}

/// Kunci pesanan lalu sengketa. `NotFound` bila bukan milik `who` (IDOR).
pub async fn lock_dispute(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    who: Who,
) -> Result<(Locked, DisputeRow), DisputeError> {
    let (b, s) = match who {
        Who::Buyer(b) => (Some(b), None),
        Who::Seller(s) => (None, Some(s)),
        Who::Any => (None, None),
    };
    let order_id: Uuid = sqlx::query_scalar(
        "SELECT d.order_id FROM disputes d JOIN orders o ON o.id = d.order_id JOIN stores st ON st.id = o.store_id \
         WHERE d.id = $1 AND ($2::uuid IS NULL OR d.opened_by = $2) AND ($3::uuid IS NULL OR st.owner_id = $3)",
    )
    .bind(dispute_id)
    .bind(b)
    .bind(s)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(DisputeError::NotFound)?;
    let o = order_flow::lock(conn, order_id, Scope::Any).await?;
    let r = sqlx::query(
        "SELECT id, order_id, opened_by, reason::text AS reason, status::text AS status, requested_amount, \
                seller_deadline_at, return_required, return_status FROM disputes WHERE id = $1 FOR UPDATE",
    )
    .bind(dispute_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok((
        o,
        DisputeRow {
            id: r.get("id"),
            order_id: r.get("order_id"),
            opened_by: r.get("opened_by"),
            reason: r.get("reason"),
            status: r.get("status"),
            requested_amount: r.get("requested_amount"),
            seller_deadline_at: r.get("seller_deadline_at"),
            return_required: r.get("return_required"),
            return_status: r.get("return_status"),
        },
    ))
}

// ------------------------------------------------------------------ T17

pub struct RefundParams<'a> {
    pub amount: i64,
    pub decision: Decision,
    pub decided_by: Option<Uuid>,
    pub actor: Actor,
    pub actor_id: Option<Uuid>,
    pub note: Option<&'a str>,
    pub return_required: bool,
}

/// T17: `DISPUTED -> REFUNDED`, sengketa `RESOLVED_REFUND`, ledger `PENDING` (`due_at`), strike penjual.
pub async fn refund(
    conn: &mut PgConnection,
    o: &Locked,
    d: &DisputeRow,
    p: &RefundParams<'_>,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<(Published, Uuid), DisputeError> {
    let published = order_flow::change(
        conn,
        o,
        &Change {
            to: Status::Refunded,
            actor: p.actor,
            actor_id: p.actor_id,
            reason: Some(p.decision.as_str()),
            meta: json!({"dispute_id": d.id.to_string(), "amount": p.amount}),
        },
        now,
    )
    .await?;
    sqlx::query(
        "UPDATE disputes SET status = 'RESOLVED_REFUND', decision = $2, decision_amount = $3, decided_by = $4, \
                decision_note = $5, decided_at = $6, return_required = $7 WHERE id = $1",
    )
    .bind(d.id)
    .bind(p.decision.as_str())
    .bind(p.amount)
    .bind(p.decided_by)
    .bind(p.note)
    .bind(now)
    .bind(p.return_required)
    .execute(&mut *conn)
    .await?;
    let ledger = Uuid::new_v4();
    let due = now + Duration::hours(cfg.refund_h);
    sqlx::query(
        "INSERT INTO refund_ledger (id, dispute_id, order_id, buyer_id, store_id, amount, status, due_at) \
         VALUES ($1,$2,$3,$4,$5,$6,'PENDING',$7)",
    )
    .bind(ledger)
    .bind(d.id)
    .bind(o.id)
    .bind(o.buyer_id)
    .bind(o.store_id)
    .bind(p.amount)
    .bind(due)
    .execute(&mut *conn)
    .await?;
    enqueue(conn, job("REFUND_SETTLEMENT_CHECK", o.id, due, "")).await?;
    order_flow::request_strike(
        conn,
        "SELLER",
        o.seller_id,
        o.id,
        "SELLER_DISPUTE_LOST",
        cfg.strike_days,
        now,
    )
    .await?;
    let text = if p.decision == Decision::RefundFull {
        "refund penuh disetujui"
    } else {
        "refund disetujui"
    };
    order_notify::dispute_update(conn, o.id, text, true, true).await?;
    Ok((published, ledger))
}

// ------------------------------------------------------------------ tanggapan penjual

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SellerAction {
    Accept,
    Contest,
}

pub struct Reply<'a> {
    pub action: SellerAction,
    pub message: Option<&'a str>,
    pub media: &'a [Uuid],
}

#[derive(Debug)]
pub struct Responded {
    pub status: String,
    pub published: Option<Published>,
    pub ledger_id: Option<Uuid>,
}

pub async fn respond(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    seller_owner: Uuid,
    reply: &Reply<'_>,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<Responded, DisputeError> {
    let (action, message, media) = (reply.action, reply.message, reply.media);
    let (o, d) = lock_dispute(conn, dispute_id, Who::Seller(seller_owner)).await?;
    if d.status != "OPEN" || now > d.seller_deadline_at {
        return Err(DisputeError::Invalid);
    }
    match action {
        SellerAction::Accept => {
            if d.contest() {
                return Err(bad(
                    "action",
                    "NOT_ALLOWED_FOR_CONTEST",
                    "Sanggahan pengantaran gagal hanya dapat dibantah.",
                ));
            }
            if let Some(m) = message {
                insert_message(conn, d.id, seller_owner, "SELLER", None, m).await?;
            }
            let total = o.total_amount;
            let amount = disputes::accepted_amount(d.requested_amount, total);
            let dec = if amount == total {
                Decision::RefundFull
            } else {
                Decision::RefundPartial
            };
            sqlx::query("UPDATE disputes SET seller_action = 'ACCEPT', seller_responded_at = $2 WHERE id = $1")
                .bind(d.id)
                .bind(now)
                .execute(&mut *conn)
                .await?;
            let (p, ledger) = refund(
                conn,
                &o,
                &d,
                &RefundParams {
                    amount,
                    decision: dec,
                    decided_by: None,
                    actor: Actor::System,
                    actor_id: Some(seller_owner),
                    note: Some("Disetujui penjual"),
                    return_required: false,
                },
                cfg,
                now,
            )
            .await?;
            Ok(Responded {
                status: "RESOLVED_REFUND".into(),
                published: Some(p),
                ledger_id: Some(ledger),
            })
        }
        SellerAction::Contest => {
            let m =
                message.ok_or_else(|| bad("message", "REQUIRED", "Pesan bantahan wajib diisi."))?;
            insert_message(conn, d.id, seller_owner, "SELLER", None, m).await?;
            insert_evidence(conn, d.id, seller_owner, "SELLER", media).await?;
            sqlx::query(
                "UPDATE disputes SET status = 'SELLER_RESPONDED', seller_action = 'CONTEST', seller_responded_at = $2 WHERE id = $1",
            )
            .bind(d.id)
            .bind(now)
            .execute(&mut *conn)
            .await?;
            Ok(Responded {
                status: "SELLER_RESPONDED".into(),
                published: None,
                ledger_id: None,
            })
        }
    }
}

// ------------------------------------------------------------------ job tenggat penjual (T17 sistem)

/// `DISPUTE_SELLER_DEADLINE`: belum menanggapi -> dianggap setuju. `None` = lewati (sudah ditanggapi,
/// sudah putus, belum jatuh tempo, atau sengketa sanggah T21).
pub async fn seller_deadline(
    conn: &mut PgConnection,
    order_id: Uuid,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<Option<Published>, DisputeError> {
    let id: Option<Uuid> = sqlx::query_scalar(concat!(
        "SELECT id FROM disputes WHERE order_id = $1 AND status = 'OPEN' AND reason <> 'DELIVERY_FAILED_CONTEST' ",
        "AND seller_deadline_at <= $2 AND status IN ",
        active!()
    ))
    .bind(order_id)
    .bind(now)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(id) = id else { return Ok(None) };
    let (o, d) = lock_dispute(conn, id, Who::Any).await?;
    if d.status != "OPEN" || o.status != Status::Disputed {
        return Ok(None);
    }
    let amount = disputes::accepted_amount(d.requested_amount, o.total_amount);
    let dec = if amount == o.total_amount {
        Decision::RefundFull
    } else {
        Decision::RefundPartial
    };
    sqlx::query(
        "UPDATE disputes SET seller_action = 'ACCEPT', seller_responded_at = NULL WHERE id = $1",
    )
    .bind(d.id)
    .execute(&mut *conn)
    .await?;
    let (p, _) = refund(
        conn,
        &o,
        &d,
        &RefundParams {
            amount,
            decision: dec,
            decided_by: None,
            actor: Actor::System,
            actor_id: None,
            note: Some("Penjual tidak menanggapi: dianggap setuju"),
            return_required: false,
        },
        cfg,
        now,
    )
    .await?;
    Ok(Some(p))
}

// ------------------------------------------------------------------ keputusan mediator

pub struct DecideInput<'a> {
    pub decision: Decision,
    pub amount: Option<i64>,
    pub return_required: bool,
    pub note: &'a str,
    /// Hanya bermakna untuk `REJECT_COMPLAINT`: klaim terbukti fiktif -> strike pembeli.
    pub false_claim: bool,
}

#[derive(Debug)]
pub struct Decided {
    pub status: String,
    pub published: Published,
    pub amount: Option<i64>,
    pub ledger_id: Option<Uuid>,
}

pub async fn decide(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    admin: Uuid,
    inp: &DecideInput<'_>,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<Decided, DisputeError> {
    let (o, d) = lock_dispute(conn, dispute_id, Who::Any).await?;
    if !d.active() || o.status != Status::Disputed {
        return Err(DisputeError::Invalid);
    }
    let amount = disputes::resolve_amount(inp.decision, inp.amount, o.total_amount, d.contest())
        .map_err(|e| match e {
            DecisionError::AmountRequired => bad("amount", "REQUIRED", "Nominal wajib diisi."),
            DecisionError::AmountOverTotal => {
                bad("amount", "OVER_TOTAL", "Nominal melebihi total pesanan.")
            }
            DecisionError::AmountNotPositive => {
                bad("amount", "NOT_POSITIVE", "Nominal harus lebih dari nol.")
            }
            DecisionError::WrongKind => bad(
                "decision",
                "WRONG_KIND",
                "Keputusan tidak berlaku untuk jenis sengketa ini.",
            ),
        })?;
    let before = json!({"status": d.status});
    let (status, published, ledger) = match inp.decision {
        Decision::RefundFull | Decision::RefundPartial => {
            let (p, l) = refund(
                conn,
                &o,
                &d,
                &RefundParams {
                    amount: amount.unwrap_or(o.total_amount),
                    decision: inp.decision,
                    decided_by: Some(admin),
                    actor: Actor::Admin,
                    actor_id: Some(admin),
                    note: Some(inp.note),
                    return_required: inp.return_required,
                },
                cfg,
                now,
            )
            .await?;
            ("RESOLVED_REFUND", p, Some(l))
        }
        Decision::RejectComplaint => {
            let p = order_flow::change(
                conn,
                &o,
                &Change {
                    to: Status::Completed,
                    actor: Actor::Admin,
                    actor_id: Some(admin),
                    reason: Some("REJECT_COMPLAINT"),
                    meta: json!({"dispute_id": d.id.to_string()}),
                },
                now,
            )
            .await?;
            finish_row(conn, &d, inp, "RESOLVED_REJECTED", admin, now).await?;
            if inp.false_claim {
                order_flow::request_strike(
                    conn,
                    "BUYER",
                    o.buyer_id,
                    o.id,
                    "BUYER_FALSE_CLAIM",
                    cfg.strike_days,
                    now,
                )
                .await?;
            }
            order_notify::dispute_update(conn, o.id, inp.decision.label(), true, true).await?;
            ("RESOLVED_REJECTED", p, None)
        }
        Decision::DeliveryFailedUpheld => {
            let p = order_flow::change(
                conn,
                &o,
                &Change {
                    to: Status::DeliveryFailed,
                    actor: Actor::Admin,
                    actor_id: Some(admin),
                    reason: Some("DELIVERY_FAILED_UPHELD"),
                    meta: json!({"dispute_id": d.id.to_string()}),
                },
                now,
            )
            .await?;
            finish_row(conn, &d, inp, "RESOLVED_DELIVERY_FAILED", admin, now).await?;
            // T19: jendela sanggah sudah terpakai; status final dan strike BUYER_NO_SHOW dari T12 dikonfirmasi.
            sqlx::query("UPDATE orders SET delivery_failed_final_at = $2 WHERE id = $1")
                .bind(o.id)
                .bind(now)
                .execute(&mut *conn)
                .await?;
            sqlx::query(
                "UPDATE strikes SET note = 'CONFIRMED_BY_MEDIATOR' WHERE order_id = $1 AND code = 'BUYER_NO_SHOW'",
            )
            .bind(o.id)
            .execute(&mut *conn)
            .await?;
            order_notify::dispute_update(conn, o.id, inp.decision.label(), true, true).await?;
            ("RESOLVED_DELIVERY_FAILED", p, None)
        }
    };
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, 'DISPUTE_DECISION', 'DISPUTE', $2, $3, $4, $5)",
    )
    .bind(admin)
    .bind(d.id.to_string())
    .bind(before)
    .bind(json!({"status": status, "decision": inp.decision.as_str(), "amount": amount}))
    .bind(inp.note)
    .execute(&mut *conn)
    .await?;
    Ok(Decided {
        status: status.to_owned(),
        published,
        amount,
        ledger_id: ledger,
    })
}

async fn finish_row(
    conn: &mut PgConnection,
    d: &DisputeRow,
    inp: &DecideInput<'_>,
    status: &str,
    admin: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE disputes SET status = $2::dispute_status, decision = $3, decided_by = $4, decision_note = $5, \
                decided_at = $6, false_claim = $7 WHERE id = $1",
    )
    .bind(d.id)
    .bind(status)
    .bind(inp.decision.as_str())
    .bind(admin)
    .bind(inp.note)
    .bind(now)
    .bind(inp.false_claim)
    .execute(conn)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------ pesan dan minta bukti

pub async fn buyer_message(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    buyer: Uuid,
    body: &str,
    media: &[Uuid],
    limit: i64,
) -> Result<i64, DisputeError> {
    let (_o, d) = lock_dispute(conn, dispute_id, Who::Buyer(buyer)).await?;
    if !d.active() {
        return Err(DisputeError::Invalid);
    }
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM dispute_messages WHERE dispute_id = $1 AND sender_role = 'BUYER'",
    )
    .bind(d.id)
    .fetch_one(&mut *conn)
    .await?;
    if n >= limit {
        return Err(DisputeError::MessageLimit);
    }
    let id = insert_message(conn, d.id, buyer, "BUYER", None, body).await?;
    insert_evidence(conn, d.id, buyer, "BUYER", media).await?;
    Ok(id)
}

/// Minta bukti ke `BUYER` atau `SELLER`; sengketa naik ke `UNDER_REVIEW`.
pub async fn request_evidence(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    admin: Uuid,
    to: &str,
    message: &str,
) -> Result<i64, DisputeError> {
    let (o, d) = lock_dispute(conn, dispute_id, Who::Any).await?;
    if !d.active() {
        return Err(DisputeError::Invalid);
    }
    let id = insert_message(conn, d.id, admin, "ADMIN", Some(to), message).await?;
    sqlx::query("UPDATE disputes SET status = 'UNDER_REVIEW' WHERE id = $1")
        .bind(d.id)
        .execute(&mut *conn)
        .await?;
    order_notify::dispute_update(
        conn,
        o.id,
        "admin meminta bukti tambahan",
        to == "SELLER",
        to == "BUYER",
    )
    .await?;
    Ok(id)
}

/// Pesan penjual tambahan (bukti susulan) saat `UNDER_REVIEW`/`SELLER_RESPONDED`.
pub async fn seller_message(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    seller_owner: Uuid,
    body: &str,
    media: &[Uuid],
) -> Result<i64, DisputeError> {
    let (_o, d) = lock_dispute(conn, dispute_id, Who::Seller(seller_owner)).await?;
    if !d.active() || d.status == "OPEN" {
        return Err(DisputeError::Invalid);
    }
    let id = insert_message(conn, d.id, seller_owner, "SELLER", None, body).await?;
    insert_evidence(conn, d.id, seller_owner, "SELLER", media).await?;
    Ok(id)
}

// ------------------------------------------------------------------ retur

pub async fn return_step(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    who: Who,
    to: &'static str,
) -> Result<(), DisputeError> {
    let (_o, d) = lock_dispute(conn, dispute_id, who).await?;
    if d.status != "RESOLVED_REFUND"
        || !d.return_required
        || !disputes::return_can_move(&d.return_status, to)
    {
        return Err(DisputeError::Invalid);
    }
    sqlx::query("UPDATE disputes SET return_status = $2 WHERE id = $1")
        .bind(d.id)
        .bind(to)
        .execute(conn)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------ ledger (T20)

#[derive(Debug, Clone)]
pub struct Ledger {
    pub id: Uuid,
    pub dispute_id: Uuid,
    pub order_id: Uuid,
    pub buyer_id: Uuid,
    pub store_id: Uuid,
    pub status: Refund,
    pub amount: i64,
    pub due_at: DateTime<Utc>,
    pub reported: bool,
}

/// Kunci ledger; `by_dispute` memilih kunci pencarian. `NotFound` bila bukan milik `who`.
pub async fn lock_ledger(
    conn: &mut PgConnection,
    key: Uuid,
    by_dispute: bool,
    who: Who,
) -> Result<Ledger, DisputeError> {
    let (b, s) = match who {
        Who::Buyer(b) => (Some(b), None),
        Who::Seller(s) => (None, Some(s)),
        Who::Any => (None, None),
    };
    let r = sqlx::query(
        "SELECT l.id, l.dispute_id, l.order_id, l.buyer_id, l.store_id, l.status::text AS status, l.amount, l.due_at, \
                l.buyer_reported_not_received AS reported \
         FROM refund_ledger l JOIN stores st ON st.id = l.store_id \
         WHERE (CASE WHEN $4 THEN l.dispute_id ELSE l.id END) = $1 \
           AND ($2::uuid IS NULL OR l.buyer_id = $2) AND ($3::uuid IS NULL OR st.owner_id = $3) \
         FOR UPDATE OF l",
    )
    .bind(key)
    .bind(b)
    .bind(s)
    .bind(by_dispute)
    .fetch_optional(conn)
    .await?
    .ok_or(DisputeError::NotFound)?;
    let status: String = r.get("status");
    Ok(Ledger {
        id: r.get("id"),
        dispute_id: r.get("dispute_id"),
        order_id: r.get("order_id"),
        buyer_id: r.get("buyer_id"),
        store_id: r.get("store_id"),
        status: Refund::parse(&status).ok_or(DisputeError::Invalid)?,
        amount: r.get("amount"),
        due_at: r.get("due_at"),
        reported: r.get("reported"),
    })
}

async fn set_ledger(
    conn: &mut PgConnection,
    id: Uuid,
    to: Refund,
    settled: Option<DateTime<Utc>>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE refund_ledger SET status = $2::refund_status, settled_at = COALESCE($3, settled_at) WHERE id = $1")
        .bind(id)
        .bind(to.as_str())
        .bind(settled)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn mark_paid(
    conn: &mut PgConnection,
    ledger_id: Uuid,
    seller_owner: Uuid,
    proof: Option<Uuid>,
    note: &str,
    now: DateTime<Utc>,
) -> Result<Ledger, DisputeError> {
    let l = lock_ledger(conn, ledger_id, false, Who::Seller(seller_owner)).await?;
    if !l.status.can_move(Refund::SellerClaimsPaid) || l.status != Refund::Pending {
        return Err(DisputeError::Invalid);
    }
    sqlx::query(
        "UPDATE refund_ledger SET status = 'SELLER_CLAIMS_PAID', claimed_paid_at = $2, seller_proof_media_id = $3, note = $4 WHERE id = $1",
    )
    .bind(l.id)
    .bind(now)
    .bind(proof)
    .bind(note)
    .execute(&mut *conn)
    .await?;
    order_notify::dispute_update(
        conn,
        l.order_id,
        "penjual menyatakan refund sudah dibayar, mohon konfirmasi",
        false,
        true,
    )
    .await?;
    Ok(Ledger {
        status: Refund::SellerClaimsPaid,
        ..l
    })
}

pub async fn buyer_confirm(
    conn: &mut PgConnection,
    dispute_id: Uuid,
    buyer: Uuid,
    received: bool,
    note: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Ledger, DisputeError> {
    let l = lock_ledger(conn, dispute_id, true, Who::Buyer(buyer)).await?;
    if !l.status.is_open() {
        return Err(DisputeError::Invalid);
    }
    if received {
        set_ledger(conn, l.id, Refund::ConfirmedByBuyer, Some(now)).await?;
        order_notify::dispute_update(
            conn,
            l.order_id,
            "pembeli mengonfirmasi menerima refund",
            true,
            false,
        )
        .await?;
        Ok(Ledger {
            status: Refund::ConfirmedByBuyer,
            ..l
        })
    } else {
        sqlx::query(
            "UPDATE refund_ledger SET buyer_reported_not_received = true, buyer_report_note = $2 WHERE id = $1",
        )
        .bind(l.id)
        .bind(note)
        .execute(&mut *conn)
        .await?;
        order_notify::dispute_update(
            conn,
            l.order_id,
            "pembeli melaporkan belum menerima refund",
            true,
            false,
        )
        .await?;
        Ok(Ledger {
            reported: true,
            ..l
        })
    }
}

pub async fn mark_defaulted(
    conn: &mut PgConnection,
    ledger_id: Uuid,
    admin: Uuid,
    note: &str,
    cfg: &Cfg,
    now: DateTime<Utc>,
) -> Result<Ledger, DisputeError> {
    let l = lock_ledger(conn, ledger_id, false, Who::Any).await?;
    if !l.status.can_move(Refund::Defaulted) || !l.reported || now < l.due_at {
        return Err(DisputeError::Invalid);
    }
    set_ledger(conn, l.id, Refund::Defaulted, Some(now)).await?;
    let owner: Uuid = sqlx::query_scalar("SELECT owner_id FROM stores WHERE id = $1")
        .bind(l.store_id)
        .fetch_one(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE stores SET status = 'SUSPENDED', status_reason = 'SELLER_REFUND_DEFAULT' WHERE id = $1 AND status = 'ACTIVE'",
    )
    .bind(l.store_id)
    .execute(&mut *conn)
    .await?;
    order_flow::request_strike(
        conn,
        "SELLER",
        owner,
        l.order_id,
        "SELLER_REFUND_DEFAULT",
        cfg.strike_days,
        now,
    )
    .await?;
    audit(
        conn,
        admin,
        "REFUND_DEFAULTED",
        l.id,
        l.status,
        Refund::Defaulted,
        note,
    )
    .await?;
    order_notify::dispute_update(
        conn,
        l.order_id,
        "refund dinyatakan wanprestasi, toko ditangguhkan",
        true,
        true,
    )
    .await?;
    Ok(Ledger {
        status: Refund::Defaulted,
        ..l
    })
}

pub async fn force(
    conn: &mut PgConnection,
    ledger_id: Uuid,
    admin: Uuid,
    note: &str,
    now: DateTime<Utc>,
) -> Result<Ledger, DisputeError> {
    let l = lock_ledger(conn, ledger_id, false, Who::Any).await?;
    if !l.status.can_move(Refund::ForcedByAdmin) {
        return Err(DisputeError::Invalid);
    }
    set_ledger(conn, l.id, Refund::ForcedByAdmin, Some(now)).await?;
    audit(
        conn,
        admin,
        "REFUND_FORCED",
        l.id,
        l.status,
        Refund::ForcedByAdmin,
        note,
    )
    .await?;
    order_notify::dispute_update(
        conn,
        l.order_id,
        "refund diselesaikan oleh admin",
        true,
        true,
    )
    .await?;
    Ok(Ledger {
        status: Refund::ForcedByAdmin,
        ..l
    })
}

async fn audit(
    conn: &mut PgConnection,
    admin: Uuid,
    action: &str,
    ledger: Uuid,
    from: Refund,
    to: Refund,
    note: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_audit_logs (admin_id, action, target_type, target_id, before, after, reason) \
         VALUES ($1, $2, 'REFUND', $3, $4, $5, $6)",
    )
    .bind(admin)
    .bind(action)
    .bind(ledger.to_string())
    .bind(json!({"status": from.as_str()}))
    .bind(json!({"status": to.as_str()}))
    .bind(note)
    .execute(conn)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------ job pendukung

/// `REFUND_SETTLEMENT_CHECK`: tandai ledger terbuka yang lewat `due_at` untuk ditindak admin (sekali).
pub async fn settlement_check(
    conn: &mut PgConnection,
    order_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let n = sqlx::query(
        "UPDATE refund_ledger SET due_flagged_at = $2 \
         WHERE order_id = $1 AND status IN ('PENDING','SELLER_CLAIMS_PAID') AND due_at <= $2 AND due_flagged_at IS NULL",
    )
    .bind(order_id)
    .bind(now)
    .execute(conn)
    .await?
    .rows_affected();
    Ok(n > 0)
}

/// `DISPUTE_ADMIN_SLA_ALERT`: sekali per sengketa yang masih aktif setelah `admin_sla_at`.
pub async fn sla_alert(
    conn: &mut PgConnection,
    order_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "UPDATE disputes SET sla_alerted_at = $2 WHERE order_id = $1 AND status IN ",
        active!(),
        " AND admin_sla_at <= $2 AND sla_alerted_at IS NULL RETURNING id"
    ))
    .bind(order_id)
    .bind(now)
    .fetch_optional(conn)
    .await
}

/// `FINALIZE_DELIVERY_FAILED`: jendela sanggah habis tanpa sengketa -> `is_final` permanen.
pub async fn finalize_delivery_failed(
    conn: &mut PgConnection,
    order_id: Uuid,
    contest_h: i64,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let n = sqlx::query(
        "UPDATE orders SET delivery_failed_final_at = $2 \
         WHERE id = $1 AND status = 'DELIVERY_FAILED' AND delivery_failed_final_at IS NULL \
           AND delivery_failed_at + make_interval(hours => $3::int) <= $2",
    )
    .bind(order_id)
    .bind(now)
    .bind(contest_h as i32)
    .execute(conn)
    .await?
    .rows_affected();
    Ok(n > 0)
}

/// Dipanggil saat pesanan menjadi `DELIVERY_FAILED` (T12) agar jendela sanggah ditutup oleh job.
pub async fn schedule_finalize(
    conn: &mut PgConnection,
    order_id: Uuid,
    failed_at: DateTime<Utc>,
    contest_h: i64,
) -> Result<(), sqlx::Error> {
    enqueue(
        conn,
        job(
            "FINALIZE_DELIVERY_FAILED",
            order_id,
            failed_at + Duration::hours(contest_h),
            "",
        ),
    )
    .await
}

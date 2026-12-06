# Sengketa dan refund (disputes-refunds)

Alur: pembeli mengajukan (T14 komplain, T16 NOT_RECEIVED, T21 sanggah gagal kirim) → penjual ACCEPT/CONTEST (24 jam, lewat = dianggap setuju oleh job) → mediator memutuskan → ledger refund (T20). Uang tidak melewati platform; ledger hanya mencatat klaim.

## Izin
| Aksi | Peran |
|---|---|
| Ajukan, pesan, konfirmasi refund/retur | BUYER (pemilik pesanan) |
| Respond, pesan, mark-paid, return-picked-up | SELLER (pemilik toko) |
| Baca antrean dan detail | semua peran admin (`ViewOrders`) |
| Keputusan (butuh re-auth), request-evidence, mark-defaulted, force | `DecideDispute`: DISPUTE_MEDIATOR, SUPER_ADMIN |

Salah audience = `403 FORBIDDEN_ROLE`; objek orang lain = `404`.

## Kode strike yang diminta
| Kode | Pemicu |
|---|---|
| `SELLER_DISPUTE_LOST` | refund (T17) lewat ACCEPT, deadline, atau keputusan mediator |
| `BUYER_FALSE_CLAIM` | keputusan REJECT_COMPLAINT dengan `false_claim=true` |
| `SELLER_REFUND_DEFAULT` | mark-defaulted (toko disuspend) |
| `BUYER_NO_SHOW` | dibuat saat T12; T19 hanya menandai catatan `CONFIRMED_BY_MEDIATOR` |

## Job
`DISPUTE_SELLER_DEADLINE`, `DISPUTE_ADMIN_SLA_ALERT`, `REFUND_SETTLEMENT_CHECK`, `FINALIZE_DELIVERY_FAILED` (dedupe `{TIPE}:{order_id}`).

## Kode galat
`COMPLAINT_WINDOW_CLOSED` (422), `ALREADY_EXISTS` (409), `IDEMPOTENCY_KEY_REUSED` (422), `DISPUTE_MESSAGE_LIMIT` (422).

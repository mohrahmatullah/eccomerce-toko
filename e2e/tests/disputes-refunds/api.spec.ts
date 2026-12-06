import { test, expect } from '@playwright/test';
import { expectError, makeAdmin, sql } from '../../support/api';
import { uploadValid } from '../../support/media';
import { jpeg } from '../../fixtures/media';
import { backdate, runJob, sellerHeaders, strikes } from '../../fixtures/orders';
import {
  adminCall, buyerCall, data, delivered, disputeStatus, failed, ledgerStatus, mediator, open, opened, photo, sellerCall, total,
} from '../../fixtures/disputes';

const ledgerId = (d: string) => sql(`SELECT id FROM refund_ledger WHERE dispute_id='${d}'`);
const decide = (request: any, a: any, id: string, body: Record<string, unknown>) => adminCall(request, a, 'post', `/disputes/${id}/decision`, body);

// disputes-refunds-C01
test('C01 komplain, penjual setuju, refund ditandai dibayar, pembeli konfirmasi', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  expect(sql(`SELECT status FROM orders WHERE id='${d.p.id}'`)).toBe('DISPUTED');
  const acc = await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'ACCEPT' });
  expect(acc.status(), await acc.text()).toBe(200);
  expect(disputeStatus(id)).toBe('RESOLVED_REFUND');
  expect(sql(`SELECT status FROM orders WHERE id='${d.p.id}'`)).toBe('REFUNDED');
  expect(ledgerStatus(id)).toBe('PENDING');
  const l = ledgerId(id);
  const paid = await sellerCall(request, d, 'post', `/refunds/${l}/mark-paid`, { note: 'Transfer tunai diserahkan' });
  expect(paid.status(), await paid.text()).toBe(200);
  expect(ledgerStatus(id)).toBe('SELLER_CLAIMS_PAID');
  const conf = await buyerCall(request, d, 'post', `/disputes/${id}/refund/confirm`, { received: true });
  expect(conf.status(), await conf.text()).toBe(200);
  expect(ledgerStatus(id)).toBe('CONFIRMED_BY_BUYER');
});

// disputes-refunds-N01
test('N01 validasi form, sengketa ganda, idempotensi', async ({ request }) => {
  const d = await delivered(request);
  const p = await photo(request, d);
  const base = { reason: 'DAMAGED', description: 'Telur pecah 4 butir', requested_amount: 1000, media_ids: [p] };
  await expectError(await open(request, d, { ...base, description: 'pendek' }), 400, 'VALIDATION_ERROR');
  await expectError(await open(request, d, { ...base, media_ids: [] }), 400, 'VALIDATION_ERROR');
  await expectError(await open(request, d, { ...base, reason: 'BAD' }), 400, 'VALIDATION_ERROR');
  await expectError(await open(request, d, { ...base, requested_amount: total(d.p.id) + 1 }), 400, 'VALIDATION_ERROR');
  const key = crypto.randomUUID();
  const a = await open(request, d, base, key);
  expect(a.status(), await a.text()).toBe(201);
  const again = await open(request, d, base, key);
  expect(again.status()).toBe(200);
  expect(sql(`SELECT count(*) FROM disputes WHERE order_id='${d.p.id}'`)).toBe('1');
  await expectError(await open(request, d, { ...base, description: 'Deskripsi lain yang berbeda' }, key), 422, 'IDEMPOTENCY_KEY_REUSED');
  await expectError(await open(request, d, base), 409, 'ALREADY_EXISTS');
});

// disputes-refunds-N02
test('N02 jendela komplain habis dan pesanan belum terkirim', async ({ request }) => {
  const d = await delivered(request);
  const p = await photo(request, d);
  backdate(d.p.id, 'delivered_at', 25 * 3600);
  sql(`UPDATE orders SET complaint_deadline_at = now() - interval '1 hour' WHERE id='${d.p.id}'`);
  await expectError(
    await open(request, d, { reason: 'DAMAGED', description: 'Telur pecah 4 butir', requested_amount: 1000, media_ids: [p] }),
    422, 'COMPLAINT_WINDOW_CLOSED',
  );
});

// disputes-refunds-N03
test('N03 penjual membantah, mediator memutuskan refund sebagian', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  const sp = await uploadValid(request, 'seller', d.w.seller, 'DISPUTE_PHOTO', 'image/jpeg', jpeg({ padTo: 30_000 }));
  const c = await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Telur dikirim utuh', media_ids: [sp] });
  expect(c.status(), await c.text()).toBe(200);
  expect(disputeStatus(id)).toBe('SELLER_RESPONDED');
  const md = await mediator(request);
  await expectError(await decide(request, md, id, { decision: 'REFUND_PARTIAL', amount: 9000 }), 400, 'VALIDATION_ERROR');
  const r = await decide(request, md, id, { decision: 'REFUND_PARTIAL', amount: 9000, note: 'Sebagian rusak sesuai foto' });
  expect(r.status(), await r.text()).toBe(200);
  expect(disputeStatus(id)).toBe('RESOLVED_REFUND');
  expect(sql(`SELECT amount FROM refund_ledger WHERE dispute_id='${id}'`)).toBe('9000');
  await expectError(await decide(request, md, id, { decision: 'REFUND_FULL', note: 'Ganda' }), 409, 'INVALID_STATE_TRANSITION');
});

// disputes-refunds-N04
test('N04 pesan ke-11 pembeli ditolak', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  for (let i = 0; i < 10; i++) {
    const r = await buyerCall(request, d, 'post', `/disputes/${id}/messages`, { body: `Pesan ${i}` });
    expect(r.status(), await r.text()).toBe(201);
  }
  await expectError(await buyerCall(request, d, 'post', `/disputes/${id}/messages`, { body: 'Pesan 11' }), 422, 'DISPUTE_MESSAGE_LIMIT');
});

// disputes-refunds-E01
test('E01 IDOR: sengketa orang lain 404, peran salah 403', async ({ request }) => {
  const a = await delivered(request);
  const b = await delivered(request);
  const id = await opened(request, a);
  expect((await buyerCall(request, b, 'get', `/disputes/${id}`)).status()).toBe(404);
  expect((await sellerCall(request, b, 'get', `/disputes/${id}`)).status()).toBe(404);
  await expectError(await sellerCall(request, b, 'post', `/disputes/${id}/respond`, { action: 'ACCEPT' }), 404, 'NOT_FOUND');
  expect((await sellerCall(request, a, 'get', `/disputes/${id}`)).status()).toBe(200);
  const wrong = await request.get(`/api/v1/buyer/disputes/${id}`, { headers: sellerHeaders(a.w) });
  expect(wrong.status()).toBe(403);
});

// disputes-refunds-E02
test('E02 seller diam melewati tenggat: dianggap setuju oleh job', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  sql(`UPDATE disputes SET seller_deadline_at = now() - interval '1 minute' WHERE id='${id}'`);
  await expectError(await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Terlambat' }), 409, 'INVALID_STATE_TRANSITION');
  expect(await runJob(d.p.id, 'DISPUTE_SELLER_DEADLINE')).toBe('DONE');
  expect(disputeStatus(id)).toBe('RESOLVED_REFUND');
  expect(strikes(d.p.id, 'SELLER_DISPUTE_LOST')).toBe(1);
});

// disputes-refunds-E03
test('E03 wanprestasi butuh laporan pembeli dan jatuh tempo', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'ACCEPT' });
  const l = ledgerId(id);
  const md = await mediator(request);
  await sellerCall(request, d, 'post', `/refunds/${l}/mark-paid`, { note: 'Sudah dibayar' });
  expect((await adminCall(request, md, 'post', `/refunds/${l}/mark-defaulted`, { note: 'Uji' })).status()).toBe(409);
  const rep = await buyerCall(request, d, 'post', `/disputes/${id}/refund/confirm`, { received: false, note: 'Belum menerima uang' });
  expect(rep.status(), await rep.text()).toBe(200);
  expect(ledgerStatus(id)).toBe('SELLER_CLAIMS_PAID');
  expect((await adminCall(request, md, 'post', `/refunds/${l}/mark-defaulted`, { note: 'Uji' })).status()).toBe(409);
  sql(`UPDATE refund_ledger SET due_at = now() - interval '1 minute' WHERE id='${l}'`);
  const r = await adminCall(request, md, 'post', `/refunds/${l}/mark-defaulted`, { note: 'Lewat jatuh tempo' });
  expect(r.status(), await r.text()).toBe(200);
  expect(ledgerStatus(id)).toBe('DEFAULTED');
  expect(strikes(d.p.id, 'SELLER_REFUND_DEFAULT')).toBe(1);
});

// disputes-refunds-E04
test('E04 admin memaksa refund selesai', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'ACCEPT' });
  const l = ledgerId(id);
  const md = await mediator(request);
  const r = await adminCall(request, md, 'post', `/refunds/${l}/force`, { note: 'Diselesaikan mediator' });
  expect(r.status(), await r.text()).toBe(200);
  expect(ledgerStatus(id)).toBe('FORCED_BY_ADMIN');
  expect((await adminCall(request, md, 'post', `/refunds/${l}/force`, { note: 'Ulang' })).status()).toBe(409);
});

// disputes-refunds-E05
test('E05 peran admin: viewer boleh baca, tidak boleh memutuskan', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Barang utuh' });
  const viewer = await makeAdmin(request, 'SUPPORT_VIEWER');
  expect((await adminCall(request, viewer, 'get', `/disputes/${id}`)).status()).toBe(200);
  await expectError(await decide(request, viewer, id, { decision: 'REFUND_FULL', note: 'x' }), 403, 'FORBIDDEN_ROLE');
  expect(disputeStatus(id)).toBe('SELLER_RESPONDED');
});

// disputes-refunds-E06
test('E06 sanggah gagal kirim (T21) dan mediator menguatkan', async ({ request }) => {
  const d = await failed(request);
  const r = await open(request, d, { description: 'Saya ada di rumah sepanjang hari', requested_amount: 0 });
  expect(r.status(), await r.text()).toBe(201);
  const id = (await data(r)).id;
  expect(sql(`SELECT reason FROM disputes WHERE id='${id}'`)).toBe('DELIVERY_FAILED_CONTEST');
  const md = await mediator(request);
  await expectError(await decide(request, md, id, { decision: 'REFUND_FULL', note: 'x' }), 400, 'VALIDATION_ERROR');
  const ok = await decide(request, md, id, { decision: 'DELIVERY_FAILED_UPHELD', note: 'Penjual menunggu, bukti valid' });
  expect(ok.status(), await ok.text()).toBe(200);
  expect(disputeStatus(id)).toBe('RESOLVED_DELIVERY_FAILED');
  await expectError(await open(request, d, { description: 'Saya ingin menyanggah lagi', requested_amount: 0 }), 422, 'COMPLAINT_WINDOW_CLOSED');
});

// disputes-refunds-M01
test('M01 mediator meminta bukti tambahan, status UNDER_REVIEW', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Barang utuh' });
  const md = await mediator(request);
  const r = await adminCall(request, md, 'post', `/disputes/${id}/request-evidence`, { to: 'BUYER', message: 'Mohon foto kemasan' });
  expect(r.status(), await r.text()).toBe(201);
  expect(disputeStatus(id)).toBe('UNDER_REVIEW');
  const sp = await sellerCall(request, d, 'post', `/disputes/${id}/messages`, { body: 'Bukti tambahan' });
  expect(sp.status(), await sp.text()).toBe(201);
});

// disputes-refunds-M02
test('M02 antrean admin terurut SLA dan job SLA tidak mengubah status', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Barang utuh' });
  const md = await mediator(request);
  sql(`UPDATE disputes SET admin_sla_at = now() - interval '1 minute' WHERE id='${id}'`);
  const q = await data(await adminCall(request, md, 'get', '/disputes?queue=true&limit=50'));
  const row = q.find((x: { id: string }) => x.id === id);
  expect(row?.sla_overdue).toBe(true);
  await runJob(d.p.id, 'DISPUTE_ADMIN_SLA_ALERT');
  expect(disputeStatus(id)).toBe('SELLER_RESPONDED');
});

// disputes-refunds-M03
test('M03 bukti hanya terbaca pihak terkait', async ({ request }) => {
  const a = await delivered(request);
  const b = await delivered(request);
  const id = await opened(request, a);
  const mid = sql(`SELECT media_id FROM dispute_evidence WHERE dispute_id='${id}' LIMIT 1`);
  expect((await buyerCall(request, a, 'get', `/disputes/${id}/evidence/${mid}/url`)).status()).toBe(200);
  expect((await sellerCall(request, a, 'get', `/disputes/${id}/evidence/${mid}/url`)).status()).toBe(200);
  expect((await buyerCall(request, b, 'get', `/disputes/${id}/evidence/${mid}/url`)).status()).toBe(404);
  expect((await sellerCall(request, b, 'get', `/disputes/${id}/evidence/${mid}/url`)).status()).toBe(404);
});

// disputes-refunds-M04
test('M04 retur wajib: penjual ambil, pembeli konfirmasi', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  await sellerCall(request, d, 'post', `/disputes/${id}/respond`, { action: 'CONTEST', message: 'Barang utuh' });
  const md = await mediator(request);
  const r = await decide(request, md, id, { decision: 'REFUND_FULL', return_required: true, note: 'Barang harus diretur' });
  expect(r.status(), await r.text()).toBe(200);
  const p = await sellerCall(request, d, 'post', `/disputes/${id}/return-picked-up`, {});
  expect(p.status(), await p.text()).toBe(200);
  expect(sql(`SELECT return_status FROM disputes WHERE id='${id}'`)).toBe('PICKED_UP');
  const c = await buyerCall(request, d, 'post', `/disputes/${id}/return/confirm`, {});
  expect(c.status(), await c.text()).toBe(200);
  expect(sql(`SELECT return_status FROM disputes WHERE id='${id}'`)).toBe('CONFIRMED');
});

// disputes-refunds-M06
test('M06 daftar sengketa pembeli dan penjual memuat sengketa', async ({ request }) => {
  const d = await delivered(request);
  const id = await opened(request, d);
  const b = await data(await buyerCall(request, d, 'get', '/disputes'));
  const s = await data(await sellerCall(request, d, 'get', '/disputes'));
  expect(b.map((x: { id: string }) => x.id)).toContain(id);
  expect(s.map((x: { id: string }) => x.id)).toContain(id);
});

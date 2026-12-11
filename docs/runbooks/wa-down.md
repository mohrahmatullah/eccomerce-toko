# Runbook: WhatsApp mati atau gagal massal

Berlaku untuk `notifications-worker`. Pesanan **tidak** diblokir: baris outbox ditulis dalam transaksi order, dikirim worker belakangan.

## Gejala
- `/admin/notifications/health` menampilkan `degraded: true` (rasio gagal WA ≥ 50% dengan minimal 5 pesan dalam 1 jam) atau metrik `wa_failure_ratio` tinggi.
- Banyak baris `WHATSAPP` berstatus `FAILED` dengan `error_code` seperti `HTTP_500`, `NETWORK`, atau `CHANNEL_NOT_CONFIGURED`.
- Penjual mengeluh tidak menerima WA, tetapi alarm FCM/Web Push tetap masuk.

## Perilaku sistem saat WA mati
1. FCM dan Web Push tetap dikirim (alarm penjual lewat aplikasi tetap bekerja).
2. Baris WA dicoba ulang dengan backoff 5 detik berlipat (maksimal 1 jam), total 8 percobaan, lalu `FAILED` permanen.
3. Pengecualian adil: bila penjual online (`last_seen_at` ≤ 60 dtk) dan semua notifikasi pesanan baru gagal karena platform, batas respons diperpanjang sekali 5 menit; bila tetap tidak ada respons, pesanan dibatalkan `PLATFORM_NOTIFY_FAILURE` tanpa strike. Kejadian dihitung di `platform_notify_failure_total`.
4. Gagal karena penerima (mis. `131026` nomor tidak terjangkau) tidak dianggap kegagalan platform.

## Penanggung jawab
| Peran | Tanggung jawab | Orang |
|---|---|---|
| On-call SRE | menjalankan langkah di bawah, memantau `wa_failure_ratio` | [VERIFY: pemilik mengisi] |
| Owner produk | menyetujui perpanjangan timer dan komunikasi ke penjual | [VERIFY] |

## Langkah
1. Periksa status Meta (status.fb.com / WhatsApp Business) dan masa berlaku `WA_ACCESS_TOKEN`; token kedaluwarsa muncul sebagai `HTTP_401`/kode 190.
2. Pastikan `WA_PHONE_NUMBER_ID`, `WA_ACCESS_TOKEN`, `WA_APP_SECRET` terisi pada proses worker.
3. Pastikan template berstatus `APPROVED` di `/admin/wa-templates`; template ditolak menyebabkan galat per-pesan, bukan kegagalan massal.
4. Setelah pulih, kirim ulang baris penting dari `/admin/notifications` (filter `status=FAILED`, tombol *Kirim ulang*; hanya OPS/SUPER). Baris yang sudah 8 percobaan tidak diulang otomatis.
5. Jangan mengirim ulang pesanan yang sudah dibatalkan atau diterima: pengingat lama tidak berguna.
6. Bila gangguan panjang, umumkan lewat kanal komunikasi penjual dan pantau `outbox_queue_depth`.

## Eskalasi
Gangguan > 30 menit dengan `degraded: true`: beri tahu owner; pertimbangkan menaikkan `seller_response_timeout_sec` sementara lewat `settings:set` (tercatat di riwayat setting).

## Verifikasi
- `wa_failure_ratio` kembali di bawah 0,10 (alert `WhatsAppFailureRatioHigh` padam) dan `/admin/notifications/health` tidak lagi `degraded`.
- `outbox_queue_depth` turun; tidak ada baris `PENDING` WhatsApp lebih tua dari 1 jam.
- Pesanan baru tetap diterima selama gangguan (FCM/Web Push masih jalan); tidak ada pesan yang memuat PIN, token, atau nomor pembeli.

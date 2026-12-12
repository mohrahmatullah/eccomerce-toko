## Context
Web memakai SvelteKit 3 + Svelte 5.57 (runes) + Tailwind 3.4; token dari `design-system/daridanke/tokens.css` dipetakan di `web/tailwind.config.ts`. Seller adalah PWA (`ssr = false` di `(seller)/seller/+layout.ts`); admin memakai grup `(admin)/admin/(app)` dengan sidebar. Mockup: `design-system/daridanke/mockups.html` bagian "Web: dashboard seller dan admin" (56 bingkai: 16 layar x 3 lebar, laci, sidebar diciutkan, keadaan, kontrol; tidak ada overflow horizontal, diperiksa dengan skrip Playwright).

## Audit (web-design-guidelines + ui-ux-pro-max, 2026-12-12)
Format `berkas:baris`, urut dari yang paling berdampak.

| # | Temuan | Lokasi | Aturan |
|---|---|---|---|
| 1 | Penjual tanpa kerangka: hanya `<main>` di tengah; menu hanya ada di dasbor sebagai tautan bergaris | `routes/(seller)/seller/+layout.svelte:5-10`, `seller/dashboard/+page.svelte:56-62` | Navigation, Accessibility (landmark) |
| 2 | Tabel memaksa `min-w-[48rem]` sehingga menggulir mendatar di bawah 768 px; tinggi baris `3.25rem` adalah angka ajaib padahal ada `--table-row-height` | `lib/components/ui/Table.svelte:18,23`, `DataTable.svelte:78,113` | Safe Areas & Layout, token |
| 3 | `DataTable` tidak dipakai halaman mana pun (hanya tesnya); `Table` tanpa urut dan paginasi; dua komponen kembar | `lib/components/ui/DataTable.svelte`, `DataTable.test.ts` | duplikasi |
| 4 | 20 keadaan memuat berupa `<p>Memuat…</p>` tanpa `role="status"`/`aria-live`, tanpa kerangka (layout bergeser) | mis. `seller/orders/+page.svelte:73`, `admin/(app)/orders/+page.svelte:63`, `seller/dashboard/+page.svelte:67` (daftar penuh: `grep -rn "Memuat…" web/src/routes`) | Accessibility (async updates), Performance (CLS) |
| 5 | Menu admin di bawah 768 px berupa deretan tautan 36 px yang menggulir mendatar | `admin/(app)/+layout.svelte:36-38,47` | Touch (44 px), Safe Areas |
| 6 | `Modal` ber-`aria-modal` tetapi fokus tidak dipindah, tidak terperangkap, tidak dikembalikan, latar tidak menutup, tanpa `overscroll-behavior: contain` | `lib/components/admin/Modal.svelte:14-24` | Focus States, Touch & Interaction |
| 7 | Tanpa tautan "Lewati ke konten" | `routes/+layout.svelte`, `app.html` | Accessibility (skip link) |
| 8 | `<html lang="en">` untuk konten bahasa Indonesia | `app.html:2` | Accessibility, Content |
| 9 | Tautan teks tanpa cincin fokus | `seller/dashboard/+page.svelte:57-60`, `seller/notifications/+page.svelte:121` | Focus States |
| 10 | `<select>` mentah, bukan komponen `Select` | `seller/dashboard/+page.svelte:85` | konsistensi, Forms |
| 11 | Kotak centang tabel 16 px (di bawah 44 px) | `DataTable.svelte:85,119` | Touch |
| 12 | Angka uang penjual tanpa `tabular-nums` (dasbor, kartu pesanan) | `seller/dashboard/+page.svelte:103`, `lib/components/orders/OrderCard.svelte:26` | Typography |
| 13 | Filter dan tab hanya `$state` (hilang saat muat ulang atau bagikan tautan) | `admin/(app)/orders/+page.svelte:19-20`, `seller/orders/+page.svelte` | Navigation & State (URL) |
| 14 | `Input` tidak menetapkan `autocomplete`/`name` bawaan; setiap form perlu meneruskannya | `lib/components/ui/Input.svelte:11-19` | Forms |

Temuan 13 dan 14 bukan bagian change ini (lihat Non-goals dan Open questions); 1-12 ditangani.

## Decisions
1. **Kerangka seller lewat grup rute `(app)`**, seperti admin sudah memakainya. Halaman terautentikasi (dashboard, orders, products, store, notifications, disputes, strikes, account) pindah ke `(seller)/seller/(app)/`; `login`, `register`, `forgot` tetap. URL tidak berubah; konsekuensinya path file dan argumen `resolve()` berubah. Alternatif: layout bersyarat berdasarkan `pathname` tanpa memindahkan berkas; ditolak karena rapuh dan tidak sejalan dengan admin. Dipilih grup rute; dikerjakan sebagai satu commit pemindahan murni.
2. **Seller: bilah bawah di bawah 768 px, sidebar mulai 768 px; lima tab** (Beranda, Pesanan, Produk, Toko, Akun). Sengketa, Strike, Sesi perangkat di Akun; Notifikasi lewat ikon lonceng (lencana titik oranye). Sejajar dengan aplikasi mobile penjual (5 tab) sehingga model mental sama. Trade-off: dua klik ke Sengketa di ponsel; sidebar desktop menampilkan semuanya.
3. **Admin: sidebar mulai 1024 px, laci di bawahnya.** Alasan: sidebar 240 px di 768 px menyisakan 528 px untuk tabel. Sidebar dapat diciutkan (rail 72 px, setiap ikon punya `aria-label`); pilihan diingat di `localStorage` dalam try/catch (kenyamanan per pengguna saja).
4. **Satu `ResponsiveTable`** menggantikan `Table` dan `DataTable`: tabel mulai 768 px, kartu di bawahnya. Pergantian lewat `MediaQuery` dari `svelte/reactivity` sehingga hanya satu cabang yang dirender (tidak menggandakan `data-testid` atau pohon aksesibilitas). Alternatif CSS-only (`hidden md:block`) ditolak karena menggandakan DOM. Bila admin dirender di server, nilai awal `MediaQuery` perlu fallback agar tidak berkedip (belum diverifikasi: cek `+layout.ts` admin dan dokumentasi `MediaQuery` saat implementasi).
5. **`<dialog>` bawaan untuk Modal dan Drawer** (`showModal()`): fokus terperangkap, Esc menutup, fokus kembali ke pemicu secara asli, `::backdrop` untuk latar. API `Modal` (`title`, `testid`, `onclose`) dipertahankan agar tes lama tetap berlaku.
6. **Aksi oranye**: seller satu per layar; Terima di daftar pesanan hijau (primary), oranye hanya di detail. Admin hijau dengan garis tipis tanpa bayangan (MASTER.md).
7. **Tanpa token baru kecuali pemetaan**: `--table-row-height` (52), `--table-row-height-compact` (40), `--table-header-height` (40) sudah ada di `tokens.css`; dipetakan ke `height.row`, `height.row-compact`, `height.table-head` di `tailwind.config.ts`. Lebar konten maksimum memakai `max-w-screen-2xl` bawaan Tailwind (1536 px), bukan angka baru.
8. **Angka tab status opsional**: dihitung dari data termuat; bila daftar dipaginasi server atau jumlah tidak diketahui, tab tampil tanpa angka. Tidak ada endpoint baru.

## Komponen bersama (`web/src/lib/components/`)
Semua Svelte 5 runes mode, tanpa `export let`, `on:`, `<slot>`, atau store; props diperlakukan dapat berubah (turunan dengan `$derived`); `$effect` dihindari (sinkronisasi ke `<dialog>` dilakukan di event handler); each-block berkunci.

| Komponen | Props (ringkas) | Catatan runes dan snippet |
|---|---|---|
| `ui/ResponsiveTable.svelte` `generics="Row extends {id: string}"` | `caption`, `columns: Column<Row>[]`, `rows`, `card: Snippet<[Row]>`, `cell?: Snippet<[Row, Column<Row>]>`, `loading`, `error`, `onretry`, `empty?: Snippet`, `selectable`, `selected = $bindable([])`, `pageSize` | `sorted`, `visible`, `pages` dengan `$derived`/`$derived.by`; `sortKey`, `dir`, `page` dengan `$state`; `wide = new MediaQuery('min-width: 768px')`; bobot kolom `kind: 'text'|'number'|'status'|'remaining'` dipertahankan dari `dataTable.ts` |
| `ui/PageHeader.svelte` | `title`, `sub?`, `actions?: Snippet` | satu `<h1>` per halaman; `text-wrap: balance` |
| `ui/StatCard.svelte` | `label`, `value`, `hint?`, `alert?`, `testid`, `variant: 'app'|'admin'` | menggantikan `admin/KpiCard.svelte`; `variant` memilih bayangan lembut vs garis tipis |
| `ui/EmptyState.svelte` | `title`, `message?`, `action?: Snippet` | ikon dekoratif `aria-hidden` |
| `ui/ErrorState.svelte` | `message`, `onretry?` | `role="alert"`; Coba lagi `Button variant="secondary"`; tidak menghapus data di atasnya |
| `ui/Skeleton.svelte` | `lines`, `variant: 'row'|'card'|'text'` | `aria-hidden`; pembungkus `aria-busy` + `role="status"` "Memuat…" |
| `shell/SellerShell.svelte` | `children`, `store` (nama, status) | `NAV_SELLER` di `lib/nav-seller.ts` (registri, dites seperti `nav.ts`); `aria-current` dari `page.url.pathname` |
| `shell/AdminShell.svelte` | `data`, `children` | memakai `navFor(role)` yang sudah ada; `Drawer` untuk < 1024 px |
| `shell/Drawer.svelte` | `open` via metode `show()`/`close()`, `label`, `children` | `<dialog>` + `onclose`; tanpa efek |
| `shell/SkipLink.svelte` | `target = '#konten'` | fokus pertama; terlihat saat fokus |
| `admin/Modal.svelte` | API lama | dibangun ulang di atas `<dialog>` |

## Strategi breakpoint
Tailwind bawaan: `sm` 640, `md` 768, `lg` 1024, `xl` 1280. Mobile-first (gaya dasar = 360).
- Seller: `< md` bilah bawah; `>= md` sidebar 208 px (240 px pada `xl`); grid kartu 1 / 2 / 3 kolom pada dasar / `md` / `xl`.
- Admin: `< lg` laci; `>= lg` sidebar 240 px; tabel `>= md`, kartu `< md`; KPI 2 / 3 / 5 kolom pada dasar / `md` / `xl`.
- Konten: gutter 16 px (dasar), 24 px (`md`); lebar maksimum `max-w-screen-2xl`.

## Pemetaan token
Tidak ada heksadesimal atau ukuran ajaib baru. Gaya dari token yang sudah dipetakan (`bg-surface`, `text-muted`, `bg-sidebar`, `shadow-card`, `rounded-card`, `min-h-touch`, `ring-ring`). Penambahan di `tailwind.config.ts`: `height.row`, `height.row-compact`, `height.table-head` (dari `--table-row-height`, `--table-row-height-compact`, `--table-header-height`). `tokens.css` tidak diedit tangan.

## Aksesibilitas (hasil audit)
`lang="id"`; `SkipLink` sebagai anak pertama `<body>`; `<main id="konten" tabindex="-1">`; landmark `<nav aria-label>` per kerangka; status titik + teks; `role="status"` pada memuat, `role="alert"` pada galat; target sentuh `min-h-touch min-w-touch`; kotak centang tabel dibungkus label 44 px; `prefers-reduced-motion` dihormati (transisi hanya `transform`/`opacity`, tanpa `transition: all`); `overscroll-behavior: contain` pada laci dan dialog; `touch-action: manipulation` pada tombol; `font-variant-numeric: tabular-nums` pada kolom angka.

## Yang tidak diubah
Kontrak API, DTO, `openapi/openapi.json`, backend, otorisasi (`navFor`, penjaga rute), data-testid yang sudah dipakai tes lama, URL, dan teks galat dari server.

## E2E scenarios
| Id | Cakupan |
|---|---|
| C01 | seller: bilah bawah ponsel, Akun ke Sengketa/Strike/Sesi |
| C02 | seller: dasbor desktop, periode, Perlu tindakan |
| C03 | seller: pesanan kartu, detail dengan bilah aksi, samaran pembeli |
| C04 | seller: produk kartu/tabel, galat form dan fokus |
| C05 | seller: Toko saya, pita persetujuan lokasi, tutup toko |
| C06 | seller: notifikasi dan sengketa berkartu |
| C07 | seller: Lewati ke konten, fokus, target 44 px, axe |
| N01 | seller: kerangka memuat lalu kosong |
| E01 | seller: galat server lalu Coba lagi |
| M01 | seller: 360/768/1280 tanpa scroll horizontal |
| C08 | admin: sidebar dan laci, Esc, peran |
| C09 | admin: ringkasan |
| C10 | admin: tabel bersama (tabel vs kartu) |
| C11 | admin: detail toko, dialog alasan |
| C12 | admin: pengaturan, galat per kolom |
| C13 | admin: dialog fokus, Lewati ke konten, axe |
| N02 | admin: tabel memuat lalu kosong |
| E02 | admin: galat tabel lalu Coba lagi |
| M02 | admin: 360/768/1280 tanpa scroll horizontal |

## Keputusan implementasi (2026-12-12)
- Skip link dipasang di dalam `SellerShell`, `AdminShell`, dan layout `(auth)`/login (bukan layout root) agar tiap halaman punya tepat satu `main#konten`.
- Halaman auth seller dipindah ke grup `(auth)` (URL tetap) supaya `<main>` pembungkus lama tidak bersarang di dalam `SellerShell`.
- Produk seller tetap kartu grid 1/2/3 kolom, bukan tabel: aksi stok inline dan pilihan massal berada di kartu, dan E2E catalog-products bergantung pada `prd-item`. Spec diselaraskan.
- Pesanan seller memakai tab status (Menunggu, Diterima, Diantar, Selesai, Semua) tanpa angka per tab (tanpa endpoint baru); Terima di daftar hijau, di detail oranye.
- Logout seller dipindah dari dasbor ke halaman Akun (`seller-logout`, gaya bahaya).
- Panel riwayat pengaturan admin tampil di bawah tabel (bukan baris bersarang) agar tabel dan kartu memakai satu markup riwayat.
- `ResponsiveTable` menambah prop `rowTestid`, `rowAttrs`, `emptyTestid`, `errorTestid`, `onmore`/`moreLabel` agar testid dan atribut E2E lama tetap ada; id baris boleh `string | number`.
- Lebar rail admin 4,5 rem ditambahkan sebagai `width.rail` di `tailwind.config.ts` [DERIVED] (tidak ada token di tokens.css).

## Open questions
- Filter dan tab ke URL (temuan 13) dan angka tab per status dari endpoint: perlu keputusan pemilik; tidak dikerjakan di change ini.
- `Input` dengan `autocomplete`/`name` bawaan (temuan 14): audit per form dikerjakan bersama tiap halaman yang disentuh, tanpa mengubah API `Input`.
- Tema gelap web: token sudah mendefinisikan; di luar cakupan.

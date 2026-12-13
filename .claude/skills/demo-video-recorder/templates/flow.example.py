"""Alur contoh: penjual login di dashboard web. Tiap fungsi = satu langkah di steps.json; `h` adalah Helper perekam
(point / click / type / highlight / unhighlight / goto / button / link / text / scroll / wait; h.page = halaman Playwright).
Dashboard memakai cookie HttpOnly, jadi login dilakukan lewat UI (bukan localStorage). Locator: data-testid, role, atau label;
tidak pernah class CSS atau koordinat (aturan E2E proyek ini). Nomor dan password berasal dari templates/start-local.example.sh."""
import os

STORAGE = {}
PHONE = os.environ.get("DEMO_SELLER_PHONE", "081200000001")
PASSWORD = "Uji-Pass-2026!"   # akun demo lokal, bukan rahasia; jangan tampilkan di caption atau narasi
OTP = "123456"                # hanya berlaku di APP_ENV=test


def steps(h):
    p = h.page

    def s1():
        h.goto("/seller/login")
        h.point(p.get_by_test_id("login-phone"))

    def s2():
        h.type(p.get_by_test_id("login-phone"), PHONE)
        h.type(p.get_by_test_id("login-password"), PASSWORD)
        h.click(p.get_by_test_id("login-submit"), settle_ms=1200)

    def s3():
        # Perangkat peramban baru meminta OTP.
        h.highlight(p.get_by_test_id("login-otp"), hold_ms=1500)
        h.type(p.get_by_test_id("login-otp"), OTP)
        h.click(p.get_by_test_id("login-submit"), settle_ms=1500)

    def s4():
        h.highlight(p.get_by_test_id("seller-dashboard"), shape="box", hold_ms=2200)

    return {"s1": s1, "s2": s2, "s3": s3, "s4": s4}

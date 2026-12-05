// Menyiapkan akun uji lewat API (OTP tetap `OTP_TEST_CODE`, hanya dev/test) dengan nomor unik per run.
// Env: ROLE = seller|buyer, API_URL (bawaan http://127.0.0.1:8080; Maestro berjalan di host).
// Keluaran: output.phone, output.password, output.otp. Tanpa data bersama antar-skenario.
var base = typeof API_URL !== 'undefined' && API_URL ? API_URL : 'http://127.0.0.1:8080';
var role = typeof ROLE !== 'undefined' && ROLE ? ROLE : 'seller';
var app = role === 'seller' ? 'com.daridanke.seller' : 'com.daridanke.buyer';

function digits(n) {
  var s = '';
  for (var i = 0; i < n; i++) s += Math.floor(Math.random() * 10);
  return s;
}
function hex(n) {
  var s = '';
  for (var i = 0; i < n; i++) s += Math.floor(Math.random() * 16).toString(16);
  return s;
}
function headers() {
  return {
    'Content-Type': 'application/json',
    'X-App-Id': app,
    'X-App-Version': '1.0.0',
    'X-Device-Id': hex(8) + '-' + hex(4) + '-4' + hex(3) + '-a' + hex(3) + '-' + hex(12),
    // IP unik per panggilan agar batas laju per-IP tidak saling mengganggu (server memakai TRUST_PROXY).
    'X-Forwarded-For': '10.' + (1 + Math.floor(Math.random() * 250)) + '.' + (1 + Math.floor(Math.random() * 250)) + '.' + (1 + Math.floor(Math.random() * 250)),
  };
}
var phone = '0812' + digits(8);
var password = 'Uji-Pass-2026!';
var otp = '123456';
var h = headers();
var req = http.post(base + '/api/v1/auth/' + role + '/otp/request', { headers: h, body: JSON.stringify({ phone: phone, purpose: 'REGISTER' }) });
if (!req.ok) throw new Error('OTP request gagal: ' + req.status + ' ' + req.body);
var reg = http.post(base + '/api/v1/auth/' + role + '/register', {
  headers: h,
  body: JSON.stringify({ phone: phone, otp_code: otp, full_name: 'Uji Maestro', password: password, accept_tos: true }),
});
if (!reg.ok) throw new Error('register gagal: ' + reg.status + ' ' + reg.body);

output.phone = phone;
output.password = password;
output.otp = otp;

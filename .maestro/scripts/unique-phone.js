// Nomor WhatsApp unik per run untuk alur pendaftaran lewat UI (tanpa membuat akun).
var s = '';
for (var i = 0; i < 8; i++) s += Math.floor(Math.random() * 10);
output.phone = '0812' + s;
output.password = 'Uji-Pass-2026!';
output.otp = '123456';

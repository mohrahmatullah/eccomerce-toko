// order-lifecycle-handover: aksi sisi lawan lewat API di tengah flow (Maestro berjalan di host).
// Env: ACTION = pin | deliver, ORDER_ID, BUYER_TOKEN, SELLER_TOKEN, API_URL (bawaan http://127.0.0.1:8080).
// `pin` mengambil PIN pembeli (output.pin); `deliver` memakai PIN itu sebagai penjual di titik toko.
var base = (typeof API_URL !== 'undefined' && API_URL ? API_URL : 'http://127.0.0.1:8080') + '/api/v1';
function hdr(app, token) {
  return {
    'Content-Type': 'application/json',
    Authorization: 'Bearer ' + token,
    'X-App-Id': app,
    'X-App-Version': '1.0.0',
    'X-Device-Id': '00000000-0000-4000-a000-0000000000aa',
    'X-Integrity-Token': 'STUB-OK',
  };
}
var h = http.get(base + '/buyer/orders/' + ORDER_ID + '/handover', { headers: hdr('com.daridanke.buyer', BUYER_TOKEN) });
if (!h.ok) throw new Error('handover gagal: ' + h.status + ' ' + h.body);
output.pin = JSON.parse(h.body).data.pin;
if (ACTION === 'deliver') {
  var fix = { lat: -6.2001, lng: 106.8166, accuracy_m: 8, is_mock: false, provider: 'fused', captured_at: new Date().toISOString() };
  var d = http.post(base + '/seller/orders/' + ORDER_ID + '/deliver', {
    headers: hdr('com.daridanke.seller', SELLER_TOKEN),
    body: JSON.stringify({ pin: output.pin, gps: fix }),
  });
  if (!d.ok) throw new Error('deliver gagal: ' + d.status + ' ' + d.body);
}

/// Aturan validasi pendaftaran toko di klien (server tetap sumber kebenaran; cermin `domain::store_rules`).
const _provinces = {
  11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 31, 32, 33, 34, 35, 36, 51, 52, 53, //
  61, 62, 63, 64, 65, 71, 72, 73, 74, 75, 76, 81, 82, 91, 92, 93, 94, 95, 96,
};

bool validNik(String nik) {
  if (!RegExp(r'^\d{16}$').hasMatch(nik)) return false;
  if (!_provinces.contains(int.parse(nik.substring(0, 2)))) return false;
  var day = int.parse(nik.substring(6, 8));
  final month = int.parse(nik.substring(8, 10));
  if (day > 40) day -= 40;
  return day >= 1 && day <= 31 && month >= 1 && month <= 12;
}

bool validStoreName(String name) {
  final n = name.trim().length;
  return n >= 3 && n <= 60;
}

/// Koordinat desimal dalam rentang bumi; `null` bila bukan angka atau di luar rentang.
({double lat, double lng})? parsePoint(String lat, String lng) {
  final a = double.tryParse(lat.trim());
  final b = double.tryParse(lng.trim());
  if (a == null || b == null) return null;
  if (a.abs() > 90 || b.abs() > 180) return null;
  return (lat: a, lng: b);
}
